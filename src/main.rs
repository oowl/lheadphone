mod bluetooth;
mod protocol;
mod state;

use bluetooth::linux::L2capSocket;
use protocol::airpods;

use rouille::{Request, Response};
use serde_json::{json, Value};
use state::{
    command_value, devices_value, state_value, AppState, BleAdvertisementState, Device, DeviceKind,
};
use std::env;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

struct NativeScanResult {
    devices: Vec<Device>,
}

fn main() {
    let port = parse_port();
    let bind_addr = format!("127.0.0.1:{port}");
    let state = Arc::new(Mutex::new(AppState::new()));

    {
        let mut state = state.lock().expect("state lock");
        state.refresh_devices();
        state.push_log(format!("Backend started on http://{bind_addr}"));
    }

    spawn_airpods_ble_scanner(Arc::clone(&state));

    println!("lheadphoned listening on http://{bind_addr}");

    rouille::start_server(bind_addr, move |request| {
        route_request(request, Arc::clone(&state))
    });
}

#[cfg(target_os = "linux")]
fn spawn_airpods_ble_scanner(state: Arc<Mutex<AppState>>) {
    thread::spawn(move || {
        let mut retry_delay = Duration::from_secs(1);
        loop {
            {
                let mut state = state.lock().expect("state lock");
                state.push_log("AirPods BLE background scanner starting".to_string());
            }

            let scan_result = bluetooth::hci::run_airpods_advertisement_scan(|advertisement| {
                let key_set = {
                    let state = state.lock().expect("state lock");
                    state.airpods_ble_key_set()
                };

                let Some(ble) = ble_advertisement_state(
                    Some(&advertisement.address),
                    Some(advertisement.rssi),
                    &advertisement.manufacturer_data,
                    &key_set,
                    true,
                ) else {
                    return;
                };

                let mut state = state.lock().expect("state lock");
                state.apply_airpods_ble_advertisement(advertisement.address, ble);
            });

            if let Err(error) = scan_result {
                let mut state = state.lock().expect("state lock");
                state.push_log(format!(
                    "AirPods BLE background scanner stopped: {error}; retrying in {}s",
                    retry_delay.as_secs()
                ));
            }

            thread::sleep(retry_delay);
            retry_delay = Duration::from_secs(5);
        }
    });
}

#[cfg(not(target_os = "linux"))]
fn spawn_airpods_ble_scanner(_state: Arc<Mutex<AppState>>) {}

fn route_request(request: &Request, state: Arc<Mutex<AppState>>) -> Response {
    if request.method() == "OPTIONS" {
        return cors(Response::text("").with_status_code(204));
    }

    rouille::router!(request,
        (GET) (/health) => {
            json_response(200, json!({"ok": true}))
        },
        (GET) (/api/logs) => {
            let state = state.lock().expect("state lock");
            json_response(200, json!({"ok": true, "logs": &state.logs}))
        },
        (GET) (/api/state) => {
            let state = state.lock().expect("state lock");
            json_response(200, state_value(&state))
        },
        (GET) (/api/devices) => {
            let mut state = state.lock().expect("state lock");
            state.refresh_devices();
            json_response(200, devices_value(&state.devices))
        },
        (POST) (/api/scan) => {
            let key_set = {
                let state = state.lock().expect("state lock");
                state.airpods_ble_key_set()
            };
            let scan_result = scan_native_headphones(&key_set);
            let mut state = state.lock().expect("state lock");
            match scan_result {
                Ok(result) => {
                    let count = result.devices.len();
                    state.replace_scanned_devices(result.devices);
                    state.push_log(format!(
                        "Native scan found {count} headphone candidate(s); AirPods BLE is updated by the background scanner"
                    ));
                }
                Err(error) => {
                    state.refresh_devices();
                    state.push_log(format!("Native scan failed: {error}"));
                }
            }
            json_response(200, state_value(&state))
        },
        (POST) (/api/connect) => {
            let body = match request_json(request) {
                Ok(body) => body,
                Err(response) => return response,
            };
            let Some(mac) = string_field(&body, "mac") else {
                return error_response(400, "missing mac");
            };
            let kind = string_field(&body, "kind")
                .map(|value| DeviceKind::from_str(&value))
                .unwrap_or(DeviceKind::Unknown);
            let mac = match resolve_airpods_connect_mac(&state, &mac) {
                Ok(mac) => mac,
                Err(error) => return error_response(404, &error),
            };

            let (response, reader) = {
                let mut locked = state.lock().expect("state lock");
                match locked.connect(&mac, kind) {
                    Ok(reader) => (json_response(200, state_value(&locked)), reader),
                    Err(error) => (error_response(404, &error), None),
                }
            };

            if let Some((connection_id, mac, reader_socket)) = reader {
                spawn_airpods_reader(Arc::clone(&state), connection_id, mac, reader_socket);
            }

            response
        },
        (POST) (/api/disconnect) => {
            let mut state = state.lock().expect("state lock");
            state.disconnect();
            json_response(200, state_value(&state))
        },
        (POST) (/api/debug/log-test) => {
            let body = request_json(request).unwrap_or(Value::Null);
            let message = string_field(&body, "message")
                .unwrap_or_else(|| "debug log pipeline test".to_string());
            let mut state = state.lock().expect("state lock");
            state.push_log(format!("DEBUG {message}"));
            json_response(200, state_value(&state))
        },
        (POST) (/api/debug/aacp-inject) => {
            let body = request_json(request).unwrap_or(Value::Null);
            let packet = match string_field(&body, "packet") {
                Some(packet) => match parse_hex_packet(&packet) {
                    Ok(packet) => packet,
                    Err(error) => return error_response(400, &error),
                },
                None => {
                    let kind = string_field(&body, "kind").unwrap_or_else(|| "battery".to_string());
                    debug_aacp_sample(&kind)
                }
            };
            let mut state = state.lock().expect("state lock");
            state.apply_aacp_packet_from("debug", &packet);
            json_response(200, command_value(&state, &packet))
        },
        (POST) (/api/airpods/noise-mode) => {
            let body = match request_json(request) {
                Ok(body) => body,
                Err(response) => return response,
            };
            let mode = match string_field(&body, "mode")
                .and_then(|value| airpods::NoiseMode::from_str(&value))
            {
                Some(value) => value,
                None => return error_response(400, "invalid noise mode"),
            };

            let packet = airpods::set_noise_mode_packet(mode);
            let mut state = state.lock().expect("state lock");
            match state
                .send_airpods_packet(&format!("AirPods SetNoiseMode({})", mode.as_str()), &packet)
            {
                Ok(()) => {
                    state.airpods.noise_mode = mode.as_str().to_string();
                    json_response(200, command_value(&state, &packet))
                }
                Err(error) => {
                    state.push_log(error.clone());
                    error_response(409, &error)
                }
            }
        },
        (POST) (/api/airpods/conversation-awareness) => {
            let body = request_json(request).unwrap_or(Value::Null);
            let enabled = bool_field(&body, "enabled").unwrap_or(false);
            let packet = airpods::set_conversation_awareness_packet(enabled);
            let mut state = state.lock().expect("state lock");
            match state.send_airpods_packet(
                &format!("AirPods SetConversationAwareness({enabled})"),
                &packet,
            ) {
                Ok(()) => {
                    state.airpods.conversation_awareness = enabled;
                    json_response(200, command_value(&state, &packet))
                }
                Err(error) => {
                    state.push_log(error.clone());
                    error_response(409, &error)
                }
            }
        },
        (POST) (/api/airpods/ear-detection) => {
            let body = request_json(request).unwrap_or(Value::Null);
            let enabled = bool_field(&body, "enabled").unwrap_or(true);
            let packet = airpods::set_ear_detection_packet(enabled);
            let mut state = state.lock().expect("state lock");
            match state.send_airpods_packet(&format!("AirPods SetEarDetection({enabled})"), &packet)
            {
                Ok(()) => {
                    state.airpods.ear_detection = enabled;
                    json_response(200, command_value(&state, &packet))
                }
                Err(error) => {
                    state.push_log(error.clone());
                    error_response(409, &error)
                }
            }
        },
        (POST) (/api/airpods/rename) => {
            let body = request_json(request).unwrap_or(Value::Null);
            let name = string_field(&body, "name").unwrap_or_default();
            if name.trim().is_empty() {
                return error_response(400, "name cannot be empty");
            }
            let packet = airpods::rename_packet(name.trim());
            let mut state = state.lock().expect("state lock");
            match state.send_airpods_packet(&format!("AirPods Rename({})", name.trim()), &packet) {
                Ok(()) => json_response(200, command_value(&state, &packet)),
                Err(error) => {
                    state.push_log(error.clone());
                    error_response(409, &error)
                }
            }
        },
        (POST) (/api/sony/ambient) => {
            let body = request_json(request).unwrap_or(Value::Null);
            let enabled = bool_field(&body, "enabled").unwrap_or(false);
            let level = i64_field(&body, "level").unwrap_or(0);
            let focus = bool_field(&body, "focusOnVoice").unwrap_or(false);
            if !(0..=19).contains(&level) {
                return error_response(400, "ambient level must be in 0..19");
            }
            let mut state = state.lock().expect("state lock");
            state.sony.ambient_enabled = enabled;
            state.sony.ambient_level = level as u8;
            state.sony.focus_on_voice = focus;
            state.push_log(format!(
                "Sony dummy SetAmbient(enabled={enabled}, level={level}, focus={focus})"
            ));
            json_response(200, state_value(&state))
        },
        (POST) (/api/sony/vpt) => {
            let body = request_json(request).unwrap_or(Value::Null);
            let preset = string_field(&body, "preset").unwrap_or_else(|| "off".to_string());
            let mut state = state.lock().expect("state lock");
            state.sony.vpt_preset = preset;
            state.sony.sound_position = "off".to_string();
            let preset = state.sony.vpt_preset.clone();
            state.push_log(format!("Sony dummy SetVptPreset({preset})"));
            json_response(200, state_value(&state))
        },
        (POST) (/api/sony/sound-position) => {
            let body = request_json(request).unwrap_or(Value::Null);
            let position = string_field(&body, "position").unwrap_or_else(|| "off".to_string());
            let mut state = state.lock().expect("state lock");
            state.sony.sound_position = position;
            state.sony.vpt_preset = "off".to_string();
            let position = state.sony.sound_position.clone();
            state.push_log(format!("Sony dummy SetSoundPosition({position})"));
            json_response(200, state_value(&state))
        },
        (POST) (/api/sony/disable-effects) => {
            let mut state = state.lock().expect("state lock");
            state.sony.ambient_enabled = false;
            state.sony.vpt_preset = "off".to_string();
            state.sony.sound_position = "off".to_string();
            state.push_log("Sony dummy DisableEffects".to_string());
            json_response(200, state_value(&state))
        },
        _ => error_response(404, "unknown endpoint")
    )
}

fn resolve_airpods_connect_mac(state: &Arc<Mutex<AppState>>, mac: &str) -> Result<String, String> {
    let key_set = {
        let state = state.lock().expect("state lock");
        if !state.is_unverified_airpods_ble_address(mac) {
            return Ok(mac.to_string());
        }
        state.airpods_ble_key_set()
    };

    let scan_result = scan_native_headphones(&key_set).map_err(|error| {
        format!("AirPods BLE address {mac} is not connectable; BlueZ scan failed: {error}")
    })?;
    let resolved_mac = scan_result
        .devices
        .iter()
        .find(|device| device.kind == DeviceKind::AirPods && !device.mac.eq_ignore_ascii_case(mac))
        .map(|device| device.mac.clone());

    if let Some(resolved_mac) = resolved_mac {
        let mut state = state.lock().expect("state lock");
        state.replace_scanned_devices(scan_result.devices);
        state.push_log(format!(
            "Resolved AirPods BLE address {mac} to AACP address {resolved_mac}"
        ));
        Ok(resolved_mac)
    } else {
        Err(format!(
            "AirPods BLE address {mac} is not an AACP connect address; press Scan or pair the AirPods in Plasma first"
        ))
    }
}

#[cfg(target_os = "linux")]
fn scan_native_headphones(keys: &airpods::BleKeySet) -> Result<NativeScanResult, String> {
    let bluez_scan = bluetooth::bluez::scan_headphones(Duration::from_secs(3));

    let devices = match bluez_scan {
        Ok(devices) => devices
            .into_iter()
            .map(|device| {
                let kind = match device.kind {
                    bluetooth::bluez::BluetoothDeviceKind::AirPods => DeviceKind::AirPods,
                    bluetooth::bluez::BluetoothDeviceKind::Sony => DeviceKind::Sony,
                    bluetooth::bluez::BluetoothDeviceKind::Headphones => DeviceKind::Headphones,
                    bluetooth::bluez::BluetoothDeviceKind::Other => DeviceKind::Unknown,
                };
                let ble = device
                    .airpods_manufacturer_data
                    .as_deref()
                    .and_then(|data| ble_advertisement_state(None, None, data, keys, false));
                Device {
                    mac: device.mac,
                    name: device.name,
                    kind,
                    connected: device.connected,
                    demo: false,
                    ble,
                }
            })
            .collect::<Vec<_>>(),
        Err(error) => return Err(error),
    };

    Ok(NativeScanResult { devices })
}

#[cfg(not(target_os = "linux"))]
fn scan_native_headphones(_keys: &airpods::BleKeySet) -> Result<NativeScanResult, String> {
    Err("native Bluetooth scan is only implemented on Linux".to_string())
}

fn ble_advertisement_state(
    source_address: Option<&str>,
    rssi: Option<i8>,
    data: &[u8],
    keys: &airpods::BleKeySet,
    verify_address: bool,
) -> Option<BleAdvertisementState> {
    let advertisement = if verify_address {
        let address = source_address?;
        airpods::parse_ble_advertisement_with_keys(address, data, keys)?
    } else {
        airpods::parse_ble_advertisement(data)?
    };
    Some(BleAdvertisementState {
        source_address: source_address.map(str::to_string),
        rssi,
        paired: advertisement.paired,
        model_id: advertisement.model_id,
        model_name: advertisement.model_name.to_string(),
        color: advertisement.color.to_string(),
        connection_state: advertisement.connection_state.to_string(),
        encrypted: advertisement.encrypted,
        address_verified: advertisement.address_verified,
        primary_left: Some(advertisement.primary_left),
        lid_open: advertisement.lid_open,
        left_in_ear: advertisement.left_in_ear,
        right_in_ear: advertisement.right_in_ear,
        left_charging: advertisement.left_charging,
        right_charging: advertisement.right_charging,
        case_charging: advertisement.case_charging,
        left_battery: advertisement.left_battery,
        right_battery: advertisement.right_battery,
        case_battery: advertisement.case_battery,
    })
}

fn spawn_airpods_reader(
    state: Arc<Mutex<AppState>>,
    connection_id: u64,
    mac: String,
    mut socket: L2capSocket,
) {
    thread::spawn(move || loop {
        match socket.read_packet() {
            Ok(packet) => {
                let mut state = state.lock().expect("state lock");
                state.apply_aacp_packet(connection_id, &mac, &packet);
            }
            Err(error) => {
                let mut state = state.lock().expect("state lock");
                state.mark_reader_closed(connection_id, &mac, error.to_string());
                break;
            }
        }
    });
}

fn parse_port() -> u16 {
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--port" {
            if let Some(value) = args.next() {
                if let Ok(port) = value.parse::<u16>() {
                    return port;
                }
            }
        }
    }

    env::var("LHEADPHONE_PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(8765)
}

fn request_json(request: &Request) -> Result<Value, Response> {
    match request.data() {
        Some(data) => serde_json::from_reader(data)
            .map_err(|error| error_response(400, &format!("invalid JSON body: {error}"))),
        None => Ok(Value::Null),
    }
}

fn string_field(body: &Value, key: &str) -> Option<String> {
    body.get(key)?.as_str().map(str::to_string)
}

fn bool_field(body: &Value, key: &str) -> Option<bool> {
    body.get(key)?.as_bool()
}

fn i64_field(body: &Value, key: &str) -> Option<i64> {
    body.get(key)?.as_i64()
}

fn json_response(status: u16, body: Value) -> Response {
    cors(Response::json(&body).with_status_code(status))
}

fn error_response(status: u16, message: &str) -> Response {
    json_response(status, json!({"ok": false, "error": message}))
}

fn cors(response: Response) -> Response {
    response
        .with_additional_header("Access-Control-Allow-Origin", "*")
        .with_additional_header("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
        .with_additional_header("Access-Control-Allow-Headers", "Content-Type")
}

fn debug_aacp_sample(kind: &str) -> Vec<u8> {
    match kind {
        "ear" | "ear-detection" => vec![0x04, 0x00, 0x04, 0x00, 0x06, 0x00, 0x00, 0x01],
        "device-info" => {
            let mut packet = vec![0x04, 0x00, 0x04, 0x00, 0x1D, 0x00];
            packet.extend_from_slice(b"Debug AirPods\0A2698\0Apple\0");
            packet
        }
        "stem" | "stem-press" => vec![0x04, 0x00, 0x04, 0x00, 0x19, 0x00, 0x06, 0x02],
        "conversation" | "conversation-awareness" => {
            vec![0x04, 0x00, 0x04, 0x00, 0x4B, 0x00, 0x02, 0x00, 0x01, 0x02]
        }
        "ble-keys" => {
            let mut packet = vec![
                0x04, 0x00, 0x04, 0x00, 0x31, 0x00, 0x02, 0x01, 0x00, 0x10, 0x00,
            ];
            packet.extend_from_slice(&[0xAA; 16]);
            packet.extend_from_slice(&[0x04, 0x00, 0x10, 0x00]);
            packet.extend_from_slice(&[0xBB; 16]);
            packet
        }
        _ => vec![
            0x04, 0x00, 0x04, 0x00, 0x04, 0x00, 0x03, 0x04, 0x01, 88, 0x02, 0x01, 0x02, 0x01, 86,
            0x02, 0x01, 0x08, 0x01, 72, 0x01, 0x01,
        ],
    }
}

fn parse_hex_packet(input: &str) -> Result<Vec<u8>, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("packet cannot be empty".to_string());
    }

    let normalized = trimmed.replace(',', " ");
    let tokens = normalized.split_whitespace().collect::<Vec<_>>();
    if tokens.len() > 1 {
        return tokens
            .iter()
            .map(|token| parse_hex_byte(token))
            .collect::<Result<Vec<_>, _>>();
    }

    let compact = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed)
        .replace([' ', ':', '-', ','], "");
    if !compact.len().is_multiple_of(2) {
        return Err("compact hex packet must have an even number of digits".to_string());
    }

    let mut bytes = Vec::with_capacity(compact.len() / 2);
    let mut index = 0;
    while index < compact.len() {
        bytes.push(parse_hex_byte(&compact[index..index + 2])?);
        index += 2;
    }
    Ok(bytes)
}

fn parse_hex_byte(token: &str) -> Result<u8, String> {
    let token = token
        .trim()
        .strip_prefix("0x")
        .or_else(|| token.trim().strip_prefix("0X"))
        .unwrap_or_else(|| token.trim());
    if token.len() != 2 {
        return Err(format!("invalid hex byte: {token}"));
    }
    u8::from_str_radix(token, 16).map_err(|_| format!("invalid hex byte: {token}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_spaced_hex_packet() {
        assert_eq!(
            parse_hex_packet("04 00 04 00 4B 00").unwrap(),
            vec![0x04, 0x00, 0x04, 0x00, 0x4B, 0x00]
        );
    }

    #[test]
    fn parses_compact_hex_packet() {
        assert_eq!(
            parse_hex_packet("040004004B00").unwrap(),
            vec![0x04, 0x00, 0x04, 0x00, 0x4B, 0x00]
        );
    }
}
