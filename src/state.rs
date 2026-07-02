use crate::bluetooth::linux::L2capSocket;
use crate::protocol::{airpods, hex};

use serde_json::{json, Value};

const AIRPODS_AACP_PSM: u16 = 0x1001;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    AirPods,
    Sony,
    Headphones,
    Unknown,
}

impl DeviceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AirPods => "airpods",
            Self::Sony => "sony",
            Self::Headphones => "headphones",
            Self::Unknown => "unknown",
        }
    }

    pub fn from_str(value: &str) -> Self {
        match value {
            "airpods" => Self::AirPods,
            "sony" => Self::Sony,
            "headphones" => Self::Headphones,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Device {
    pub mac: String,
    pub name: String,
    pub kind: DeviceKind,
    pub connected: bool,
    pub demo: bool,
    pub ble: Option<BleAdvertisementState>,
}

#[derive(Debug, Clone)]
pub struct BatteryState {
    pub left: Option<u8>,
    pub right: Option<u8>,
    pub case_: Option<u8>,
    pub left_status: String,
    pub right_status: String,
    pub case_status: String,
}

impl BatteryState {
    fn apply_aacp_entry(&mut self, entry: &airpods::BatteryEntry) {
        let status = entry.status.as_str().to_string();
        let level = (entry.status != airpods::BatteryStatus::Disconnected).then_some(entry.level);

        match entry.component {
            airpods::BatteryComponent::Left => {
                if let Some(level) = level {
                    self.left = Some(level);
                }
                self.left_status = status;
            }
            airpods::BatteryComponent::Right => {
                if let Some(level) = level {
                    self.right = Some(level);
                }
                self.right_status = status;
            }
            airpods::BatteryComponent::Case => {
                if let Some(level) = level {
                    self.case_ = Some(level);
                }
                self.case_status = status;
            }
            airpods::BatteryComponent::Unknown(_) => {}
        }
    }

    fn apply_ble_advertisement(&mut self, ble: &BleAdvertisementState) {
        Self::apply_ble_part(
            &mut self.left,
            &mut self.left_status,
            ble.left_battery,
            ble.left_charging,
        );
        Self::apply_ble_part(
            &mut self.right,
            &mut self.right_status,
            ble.right_battery,
            ble.right_charging,
        );
        Self::apply_ble_part(
            &mut self.case_,
            &mut self.case_status,
            ble.case_battery,
            ble.case_charging,
        );
    }

    fn apply_ble_part(
        slot: &mut Option<u8>,
        status: &mut String,
        battery: Option<u8>,
        charging: Option<bool>,
    ) {
        if let Some(battery) = battery {
            *slot = Some(battery);
            *status = ble_battery_status(charging).to_string();
        }
    }
}

#[derive(Debug, Clone)]
pub struct BleAdvertisementState {
    pub source_address: Option<String>,
    pub rssi: Option<i8>,
    pub paired: bool,
    pub model_id: u16,
    pub model_name: String,
    pub color: String,
    pub connection_state: String,
    pub encrypted: bool,
    pub address_verified: bool,
    pub primary_left: Option<bool>,
    pub lid_open: Option<bool>,
    pub left_in_ear: Option<bool>,
    pub right_in_ear: Option<bool>,
    pub left_charging: Option<bool>,
    pub right_charging: Option<bool>,
    pub case_charging: Option<bool>,
    pub left_battery: Option<u8>,
    pub right_battery: Option<u8>,
    pub case_battery: Option<u8>,
}

#[derive(Debug, Clone)]
pub struct BleKeyState {
    pub key_type: u8,
    pub kind: String,
    pub length: usize,
    pub value: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct AirPodsState {
    pub noise_mode: String,
    pub conversation_awareness: bool,
    pub conversation_level: Option<u8>,
    pub conversation_state: String,
    pub ear_detection: bool,
    pub primary_left: Option<bool>,
    pub left_ear: String,
    pub right_ear: String,
    pub primary_ear: String,
    pub secondary_ear: String,
    pub ble: Option<BleAdvertisementState>,
    pub device_info: Vec<String>,
    pub ble_keys: Vec<BleKeyState>,
    pub last_stem_press: Option<String>,
    pub battery: BatteryState,
}

#[derive(Debug, Clone)]
pub struct SonyState {
    pub ambient_enabled: bool,
    pub ambient_level: u8,
    pub focus_on_voice: bool,
    pub vpt_preset: String,
    pub sound_position: String,
}

#[derive(Debug)]
struct AirPodsConnection {
    id: u64,
    mac: String,
    socket: L2capSocket,
}

#[derive(Debug)]
pub struct AppState {
    pub devices: Vec<Device>,
    pub selected_mac: Option<String>,
    pub selected_name: Option<String>,
    pub selected_kind: DeviceKind,
    pub transport: String,
    next_connection_id: u64,
    airpods_connection: Option<AirPodsConnection>,
    pub airpods: AirPodsState,
    pub sony: SonyState,
    pub logs: Vec<String>,
    log_sequence: u64,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            devices: Vec::new(),
            selected_mac: None,
            selected_name: None,
            selected_kind: DeviceKind::Unknown,
            transport: "airpods-l2cap".to_string(),
            next_connection_id: 1,
            airpods_connection: None,
            airpods: AirPodsState {
                noise_mode: "off".to_string(),
                conversation_awareness: false,
                conversation_level: None,
                conversation_state: "unknown".to_string(),
                ear_detection: true,
                primary_left: None,
                left_ear: "unknown".to_string(),
                right_ear: "unknown".to_string(),
                primary_ear: "unknown".to_string(),
                secondary_ear: "unknown".to_string(),
                ble: None,
                device_info: Vec::new(),
                ble_keys: Vec::new(),
                last_stem_press: None,
                battery: BatteryState {
                    left: None,
                    right: None,
                    case_: None,
                    left_status: "unknown".to_string(),
                    right_status: "unknown".to_string(),
                    case_status: "unknown".to_string(),
                },
            },
            sony: SonyState {
                ambient_enabled: false,
                ambient_level: 12,
                focus_on_voice: false,
                vpt_preset: "off".to_string(),
                sound_position: "off".to_string(),
            },
            logs: Vec::new(),
            log_sequence: 1,
        }
    }

    pub fn refresh_devices(&mut self) {
        let mut devices = std::mem::take(&mut self.devices);
        for device in &mut devices {
            device.connected = self.is_connected_mac(&device.mac);
            if device.kind == DeviceKind::AirPods && device.ble.is_none() {
                device.ble = self.airpods.ble.clone();
            }
        }

        if let Some(mac) = self.selected_mac.clone() {
            if let Some(device) = devices.iter_mut().find(|device| device.mac == mac) {
                device.name = self
                    .selected_name
                    .clone()
                    .unwrap_or_else(|| device.name.clone());
                device.kind = self.selected_kind;
                device.connected = self.is_connected_mac(&mac);
                if device.kind == DeviceKind::AirPods && device.ble.is_none() {
                    device.ble = self.airpods.ble.clone();
                }
            } else {
                devices.push(Device {
                    mac: mac.clone(),
                    name: self
                        .selected_name
                        .clone()
                        .unwrap_or_else(|| "AirPods".to_string()),
                    kind: self.selected_kind,
                    connected: self.is_connected_mac(&mac),
                    demo: false,
                    ble: None,
                });
            }
        }

        self.refresh_airpods_ble_from_devices(&devices);
        self.devices = devices;
    }

    pub fn replace_scanned_devices(&mut self, devices: Vec<Device>) {
        self.devices = devices;
        self.refresh_devices();
    }

    fn refresh_airpods_ble_from_devices(&mut self, devices: &[Device]) {
        let latest_ble = devices
            .iter()
            .filter(|device| device.kind == DeviceKind::AirPods)
            .find_map(|device| device.ble.clone());

        if let Some(ble) = latest_ble {
            self.airpods.ble = Some(ble.clone());
            self.airpods.primary_left = ble.primary_left;
            if self.airpods_connection.is_none() {
                self.airpods.battery.apply_ble_advertisement(&ble);
            }
        }
    }

    pub fn apply_airpods_ble_advertisement(
        &mut self,
        source_address: String,
        ble: BleAdvertisementState,
    ) {
        let should_log = should_log_ble_update(self.airpods.ble.as_ref(), &ble);
        self.airpods.ble = Some(ble.clone());
        self.airpods.primary_left = ble.primary_left;
        if self.airpods_connection.is_none() {
            self.airpods.battery.apply_ble_advertisement(&ble);
        }

        let target_index = self
            .selected_mac
            .as_ref()
            .filter(|_| self.selected_kind == DeviceKind::AirPods)
            .and_then(|mac| {
                self.devices
                    .iter()
                    .position(|device| device.mac == mac.as_str())
            })
            .or_else(|| {
                self.devices
                    .iter()
                    .position(|device| device.kind == DeviceKind::AirPods)
            });

        if let Some(index) = target_index {
            let connected = self.is_connected_mac(&self.devices[index].mac);
            let device = &mut self.devices[index];
            device.kind = DeviceKind::AirPods;
            if device.name == "AirPods" || device.name.is_empty() {
                device.name = ble.model_name.clone();
            }
            device.connected = connected;
            device.ble = Some(ble.clone());
        } else {
            let (mac, name) = if self.selected_kind == DeviceKind::AirPods {
                (
                    self.selected_mac.clone().unwrap_or(source_address.clone()),
                    self.selected_name
                        .clone()
                        .unwrap_or_else(|| ble.model_name.clone()),
                )
            } else {
                (source_address.clone(), ble.model_name.clone())
            };
            let connected = self.is_connected_mac(&mac);
            self.devices.push(Device {
                mac,
                name,
                kind: DeviceKind::AirPods,
                connected,
                demo: false,
                ble: Some(ble.clone()),
            });
        }

        if should_log {
            self.push_log(format!(
                "AirPods BLE update from {source_address}: {} state={} primary_side={} verified={} L={} R={} case={}",
                ble.model_name,
                ble.connection_state,
                primary_side_name(ble.primary_left),
                ble.address_verified,
                render_option_u8_percent(ble.left_battery),
                render_option_u8_percent(ble.right_battery),
                render_option_u8_percent(ble.case_battery)
            ));
        }
    }

    pub fn airpods_ble_key_set(&self) -> airpods::BleKeySet {
        let keys = self
            .airpods
            .ble_keys
            .iter()
            .map(|key| airpods::BleKeyMaterial {
                key_type: key.key_type,
                value: key.value.clone(),
            })
            .collect::<Vec<_>>();
        airpods::BleKeySet::from_materials(&keys)
    }

    fn is_connected_mac(&self, mac: &str) -> bool {
        self.selected_mac
            .as_deref()
            .map(|selected| selected == mac)
            .unwrap_or(false)
            && match self.selected_kind {
                DeviceKind::AirPods => self.airpods_connection.is_some(),
                DeviceKind::Sony => true,
                DeviceKind::Headphones | DeviceKind::Unknown => false,
            }
    }

    pub fn connect(
        &mut self,
        mac: &str,
        kind_hint: DeviceKind,
    ) -> Result<Option<(u64, String, L2capSocket)>, String> {
        if kind_hint == DeviceKind::Sony {
            self.selected_mac = Some(mac.to_string());
            self.selected_name = Some("Dummy Sony".to_string());
            self.selected_kind = DeviceKind::Sony;
            self.refresh_devices();
            self.push_log(
                "Sony is currently a dummy target; no Bluetooth transport opened".to_string(),
            );
            return Ok(None);
        }
        if kind_hint == DeviceKind::Headphones {
            return Err("Only AirPods AACP is implemented for real Bluetooth control".to_string());
        }

        if let Some(connection) = self.airpods_connection.take() {
            connection.socket.shutdown();
        }

        let mut socket = L2capSocket::connect_psm(mac, AIRPODS_AACP_PSM)
            .map_err(|error| format!("AirPods L2CAP connect failed: {error}"))?;

        let bootstrap_packets = [
            ("handshake", airpods::HANDSHAKE.as_slice()),
            ("feature-flags", airpods::FEATURE_FLAGS.as_slice()),
            (
                "notification-request",
                airpods::NOTIFICATION_REQUEST.as_slice(),
            ),
        ];
        for (label, packet) in bootstrap_packets {
            socket
                .send_packet(packet)
                .map_err(|error| format!("AirPods bootstrap send failed: {error}"))?;
            self.push_log(format!("TX AACP bootstrap {label} -> {}", hex(packet)));
        }

        let keys_packet = airpods::request_ble_keys_packet();
        socket
            .send_packet(&keys_packet)
            .map_err(|error| format!("AirPods BLE key request failed: {error}"))?;
        self.push_log(format!("TX AACP request-ble-keys -> {}", hex(&keys_packet)));

        let reader_socket = socket
            .try_clone()
            .map_err(|error| format!("AirPods L2CAP reader clone failed: {error}"))?;
        let connection_id = self.next_connection_id;
        self.next_connection_id = self.next_connection_id.wrapping_add(1).max(1);
        self.airpods_connection = Some(AirPodsConnection {
            id: connection_id,
            mac: mac.to_string(),
            socket,
        });
        self.selected_mac = Some(mac.to_string());
        self.selected_name = Some("AirPods".to_string());
        self.selected_kind = DeviceKind::AirPods;
        self.refresh_devices();

        self.push_log(format!("Connected AirPods AACP L2CAP PSM 0x1001 at {mac}"));
        Ok(Some((connection_id, mac.to_string(), reader_socket)))
    }

    pub fn is_unverified_airpods_ble_address(&self, mac: &str) -> bool {
        self.airpods
            .ble
            .as_ref()
            .map(|ble| is_unverified_ble_source_address(ble, mac))
            .unwrap_or(false)
            || self.devices.iter().any(|device| {
                device.kind == DeviceKind::AirPods
                    && device.mac.eq_ignore_ascii_case(mac)
                    && device
                        .ble
                        .as_ref()
                        .map(|ble| is_unverified_ble_source_address(ble, mac))
                        .unwrap_or(false)
            })
    }

    pub fn disconnect(&mut self) {
        if let Some(connection) = self.airpods_connection.take() {
            connection.socket.shutdown();
        }
        if let Some(name) = self.selected_name.take() {
            self.push_log(format!("Disconnected {name}"));
        }
        self.selected_mac = None;
        self.selected_kind = DeviceKind::Unknown;
        for item in &mut self.devices {
            item.connected = false;
        }
    }

    fn is_current_airpods_connection(&self, connection_id: u64, mac: &str) -> bool {
        self.airpods_connection
            .as_ref()
            .map(|connection| connection.id == connection_id && connection.mac == mac)
            .unwrap_or(false)
    }

    pub fn push_log(&mut self, message: String) {
        let sequence = self.log_sequence;
        self.log_sequence = self.log_sequence.wrapping_add(1).max(1);
        self.logs.insert(0, format!("#{sequence:04} {message}"));
        if self.logs.len() > 80 {
            self.logs.truncate(80);
        }
    }

    pub fn send_airpods_packet(&mut self, label: &str, packet: &[u8]) -> Result<(), String> {
        let Some(connection) = self.airpods_connection.as_mut() else {
            return Err("AirPods L2CAP socket is not connected".to_string());
        };
        let mac = connection.mac.clone();
        connection
            .socket
            .send_packet(packet)
            .map_err(|error| format!("{label} send failed: {error}"))?;
        self.push_log(format!("{label} to {mac} -> {}", hex(packet)));
        Ok(())
    }

    pub fn apply_aacp_packet(&mut self, connection_id: u64, mac: &str, packet: &[u8]) {
        if !self.is_current_airpods_connection(connection_id, mac) {
            return;
        }

        self.apply_aacp_packet_from(mac, packet);
    }

    pub fn apply_aacp_packet_from(&mut self, mac: &str, packet: &[u8]) {
        let opcode = airpods::opcode(packet)
            .map(|opcode| format!("opcode=0x{opcode:02X}"))
            .unwrap_or_else(|| "unframed".to_string());
        self.push_log(format!(
            "RX AACP from {mac} {opcode} len={} <- {}",
            packet.len(),
            hex(packet)
        ));

        match airpods::parse_packet(packet) {
            Some(airpods::AacpEvent::Battery(entries)) => {
                if let Some(primary_left) = primary_left_from_battery_entries(&entries) {
                    self.airpods.primary_left = Some(primary_left);
                }
                for entry in entries {
                    self.airpods.battery.apply_aacp_entry(&entry);
                }
                self.push_log(format!(
                    "AACP battery update from {mac} primary_side={}",
                    primary_side_name(self.airpods.primary_left)
                ));
            }
            Some(airpods::AacpEvent::EarDetection { primary, secondary }) => {
                self.airpods.primary_ear = primary.to_string();
                self.airpods.secondary_ear = secondary.to_string();
                match self.airpods.primary_left {
                    Some(true) => {
                        self.airpods.left_ear = primary.to_string();
                        self.airpods.right_ear = secondary.to_string();
                    }
                    Some(false) => {
                        self.airpods.left_ear = secondary.to_string();
                        self.airpods.right_ear = primary.to_string();
                    }
                    None => {
                        self.airpods.left_ear = "unknown".to_string();
                        self.airpods.right_ear = "unknown".to_string();
                    }
                }
                self.push_log(format!(
                    "AACP ear detection primary={primary} secondary={secondary} primary_side={} left={} right={}",
                    primary_side_name(self.airpods.primary_left),
                    self.airpods.left_ear,
                    self.airpods.right_ear
                ));
            }
            Some(airpods::AacpEvent::DeviceInformation(info)) => {
                self.airpods.device_info = info.fields;
                if let Some(name) = self.airpods.device_info.first().cloned() {
                    self.selected_name = Some(name);
                    self.refresh_devices();
                }
                self.push_log("AACP device information updated".to_string());
            }
            Some(airpods::AacpEvent::BleKeys(keys)) => {
                self.airpods.ble_keys = keys
                    .into_iter()
                    .map(|key| BleKeyState {
                        key_type: key.key_type,
                        kind: key.kind().to_string(),
                        length: key.value.len(),
                        value: key.value,
                    })
                    .collect();
                self.push_log(format!(
                    "AACP BLE key response: {}",
                    ble_key_summary(&self.airpods.ble_keys)
                ));
            }
            Some(airpods::AacpEvent::StemPress(press)) => {
                let rendered = format!("{} {}", press.side.as_str(), press.press_type.as_str());
                self.airpods.last_stem_press = Some(rendered.clone());
                self.push_log(format!("AACP stem press {rendered}"));
            }
            Some(airpods::AacpEvent::ConversationAwareness { level, state }) => {
                self.airpods.conversation_level = Some(level);
                self.airpods.conversation_state = state.to_string();
                self.push_log(format!(
                    "AACP conversation awareness level={level} state={state}"
                ));
            }
            Some(airpods::AacpEvent::Control { identifier, data }) => {
                self.push_log(format!(
                    "AACP control echo/event identifier=0x{identifier:02X} data={}",
                    hex(&data)
                ));
            }
            Some(airpods::AacpEvent::Unknown { opcode, payload }) => {
                self.push_log(format!(
                    "AACP unknown opcode=0x{opcode:02X} payload={}",
                    hex(&payload)
                ));
            }
            None => {
                self.push_log(format!("AACP unframed packet {}", hex(packet)));
            }
        }
    }

    pub fn mark_reader_closed(&mut self, connection_id: u64, mac: &str, reason: String) {
        if !self.is_current_airpods_connection(connection_id, mac) {
            return;
        }

        self.airpods_connection = None;
        self.refresh_devices();
        self.push_log(format!("AirPods AACP reader closed for {mac}: {reason}"));
    }
}

fn primary_left_from_battery_entries(entries: &[airpods::BatteryEntry]) -> Option<bool> {
    entries.iter().find_map(|entry| match entry.component {
        airpods::BatteryComponent::Left => Some(true),
        airpods::BatteryComponent::Right => Some(false),
        airpods::BatteryComponent::Case | airpods::BatteryComponent::Unknown(_) => None,
    })
}

pub fn primary_side_name(primary_left: Option<bool>) -> &'static str {
    match primary_left {
        Some(true) => "left",
        Some(false) => "right",
        None => "unknown",
    }
}

fn is_unverified_ble_source_address(ble: &BleAdvertisementState, mac: &str) -> bool {
    !ble.address_verified
        && ble
            .source_address
            .as_deref()
            .map(|source_address| source_address.eq_ignore_ascii_case(mac))
            .unwrap_or(false)
}

fn ble_battery_status(charging: Option<bool>) -> &'static str {
    match charging {
        Some(true) => "charging",
        Some(false) => "discharging",
        None => "ble",
    }
}

fn should_log_ble_update(
    previous: Option<&BleAdvertisementState>,
    current: &BleAdvertisementState,
) -> bool {
    let Some(previous) = previous else {
        return true;
    };

    previous.model_id != current.model_id
        || previous.connection_state != current.connection_state
        || previous.encrypted != current.encrypted
        || previous.address_verified != current.address_verified
        || previous.primary_left != current.primary_left
        || previous.lid_open != current.lid_open
        || previous.left_in_ear != current.left_in_ear
        || previous.right_in_ear != current.right_in_ear
        || previous.left_charging != current.left_charging
        || previous.right_charging != current.right_charging
        || previous.case_charging != current.case_charging
        || previous.left_battery != current.left_battery
        || previous.right_battery != current.right_battery
        || previous.case_battery != current.case_battery
}

fn render_option_u8_percent(value: Option<u8>) -> String {
    value
        .map(|value| format!("{value}%"))
        .unwrap_or_else(|| "--".to_string())
}

pub fn command_value(state: &AppState, packet: &[u8]) -> Value {
    json!({
        "ok": true,
        "packet": hex(packet),
        "state": state_value(state),
    })
}

pub fn state_value(state: &AppState) -> Value {
    json!({
        "ok": true,
        "transport": &state.transport,
        "selected": {
            "mac": state.selected_mac.as_deref(),
            "name": state.selected_name.as_deref(),
            "kind": state.selected_kind.as_str(),
        },
        "devices": devices_value(&state.devices),
        "airpods": {
            "noiseMode": &state.airpods.noise_mode,
            "conversationAwareness": state.airpods.conversation_awareness,
            "conversationLevel": state.airpods.conversation_level,
            "conversationState": &state.airpods.conversation_state,
            "earDetection": state.airpods.ear_detection,
            "primaryLeft": state.airpods.primary_left,
            "primarySide": primary_side_name(state.airpods.primary_left),
            "leftEar": &state.airpods.left_ear,
            "rightEar": &state.airpods.right_ear,
            "primaryEar": &state.airpods.primary_ear,
            "secondaryEar": &state.airpods.secondary_ear,
            "ble": ble_advertisement_value(state.airpods.ble.as_ref()),
            "lastStemPress": state.airpods.last_stem_press.as_deref(),
            "deviceInfo": &state.airpods.device_info,
            "bleKeys": ble_keys_value(&state.airpods.ble_keys),
            "battery": {
                "left": state.airpods.battery.left,
                "right": state.airpods.battery.right,
                "case": state.airpods.battery.case_,
                "leftStatus": &state.airpods.battery.left_status,
                "rightStatus": &state.airpods.battery.right_status,
                "caseStatus": &state.airpods.battery.case_status,
            },
        },
        "sony": {
            "ambientEnabled": state.sony.ambient_enabled,
            "ambientLevel": state.sony.ambient_level,
            "focusOnVoice": state.sony.focus_on_voice,
            "vptPreset": &state.sony.vpt_preset,
            "soundPosition": &state.sony.sound_position,
        },
        "logs": &state.logs,
    })
}

pub fn devices_value(devices: &[Device]) -> Value {
    Value::Array(devices.iter().map(device_value).collect())
}

fn device_value(device: &Device) -> Value {
    json!({
        "mac": &device.mac,
        "name": &device.name,
        "kind": device.kind.as_str(),
        "connected": device.connected,
        "demo": device.demo,
        "ble": ble_advertisement_value(device.ble.as_ref()),
    })
}

fn ble_advertisement_value(value: Option<&BleAdvertisementState>) -> Value {
    let Some(value) = value else {
        return Value::Null;
    };

    json!({
        "sourceAddress": value.source_address.as_deref(),
        "rssi": value.rssi,
        "paired": value.paired,
        "modelId": value.model_id,
        "modelName": &value.model_name,
        "color": &value.color,
        "connectionState": &value.connection_state,
        "encrypted": value.encrypted,
        "addressVerified": value.address_verified,
        "primaryLeft": value.primary_left,
        "primarySide": primary_side_name(value.primary_left),
        "lidOpen": value.lid_open,
        "leftInEar": value.left_in_ear,
        "rightInEar": value.right_in_ear,
        "leftCharging": value.left_charging,
        "rightCharging": value.right_charging,
        "caseCharging": value.case_charging,
        "leftBattery": value.left_battery,
        "rightBattery": value.right_battery,
        "caseBattery": value.case_battery,
    })
}

fn ble_keys_value(values: &[BleKeyState]) -> Value {
    Value::Array(
        values
            .iter()
            .map(|value| {
                json!({
                    "type": value.key_type,
                    "kind": &value.kind,
                    "length": value.length,
                    "value": hex(&value.value),
                })
            })
            .collect(),
    )
}

fn ble_key_summary(values: &[BleKeyState]) -> String {
    if values.is_empty() {
        return "no key material".to_string();
    }

    values
        .iter()
        .map(|value| format!("{}(0x{:02X})={}B", value.kind, value.key_type, value.length))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_first_aacp_battery_pod_to_primary_side() {
        let entries = vec![
            airpods::BatteryEntry {
                component: airpods::BatteryComponent::Right,
                level: 75,
                status: airpods::BatteryStatus::Discharging,
            },
            airpods::BatteryEntry {
                component: airpods::BatteryComponent::Left,
                level: 80,
                status: airpods::BatteryStatus::Discharging,
            },
        ];

        assert_eq!(primary_left_from_battery_entries(&entries), Some(false));
    }

    #[test]
    fn preserves_previous_battery_when_aacp_entry_is_disconnected() {
        let mut state = AppState::new();
        state.airpods.battery.case_ = Some(80);
        state.airpods.battery.case_status = "charging".to_string();
        let packet = [
            0x04, 0x00, 0x04, 0x00, 0x04, 0x00, 0x03, 0x02, 0x01, 0x3B, 0x02, 0x01, 0x04, 0x01,
            0x44, 0x02, 0x01, 0x08, 0x01, 0x00, 0x04, 0x01,
        ];

        state.apply_aacp_packet_from("AA:BB:CC:DD:EE:FF", &packet);

        assert_eq!(state.airpods.battery.right, Some(59));
        assert_eq!(state.airpods.battery.left, Some(68));
        assert_eq!(state.airpods.battery.case_, Some(80));
        assert_eq!(state.airpods.battery.case_status, "disconnected");
    }

    #[test]
    fn preserves_last_known_case_battery_when_ble_case_is_unknown() {
        let mut state = AppState::new();

        state.apply_airpods_ble_advertisement(
            "AA:BB:CC:DD:EE:FF".to_string(),
            test_ble_advertisement(Some(80), Some(true)),
        );
        state.apply_airpods_ble_advertisement(
            "AA:BB:CC:DD:EE:FF".to_string(),
            test_ble_advertisement(None, None),
        );

        assert_eq!(state.airpods.battery.case_, Some(80));
        assert_eq!(state.airpods.battery.case_status, "charging");
    }

    #[test]
    fn detects_unverified_ble_source_addresses() {
        let mut state = AppState::new();
        state.apply_airpods_ble_advertisement(
            "7C:9E:3D:6D:6C:ED".to_string(),
            test_ble_advertisement(Some(80), Some(true)),
        );

        assert!(state.is_unverified_airpods_ble_address("7C:9E:3D:6D:6C:ED"));

        state.devices.clear();
        state.devices.push(Device {
            mac: "50:F3:51:E8:94:5E".to_string(),
            name: "AirPods Pro".to_string(),
            kind: DeviceKind::AirPods,
            connected: false,
            demo: false,
            ble: state.airpods.ble.clone(),
        });

        assert!(!state.is_unverified_airpods_ble_address("50:F3:51:E8:94:5E"));
    }

    #[test]
    fn maps_aacp_primary_secondary_ear_detection_to_physical_sides() {
        let mut state = AppState::new();
        state.airpods.primary_left = Some(false);
        let packet = [0x04, 0x00, 0x04, 0x00, 0x06, 0x00, 0x00, 0x02];

        state.apply_aacp_packet_from("AA:BB:CC:DD:EE:FF", &packet);

        assert_eq!(state.airpods.primary_ear, "in_ear");
        assert_eq!(state.airpods.secondary_ear, "in_case");
        assert_eq!(state.airpods.left_ear, "in_case");
        assert_eq!(state.airpods.right_ear, "in_ear");
    }

    fn test_ble_advertisement(
        case_battery: Option<u8>,
        case_charging: Option<bool>,
    ) -> BleAdvertisementState {
        BleAdvertisementState {
            source_address: Some("7C:9E:3D:6D:6C:ED".to_string()),
            rssi: Some(-42),
            paired: true,
            model_id: 0x2420,
            model_name: "AirPods Pro 2 USB-C".to_string(),
            color: "white".to_string(),
            connection_state: "music".to_string(),
            encrypted: true,
            address_verified: false,
            primary_left: Some(false),
            lid_open: Some(true),
            left_in_ear: Some(false),
            right_in_ear: Some(true),
            left_charging: Some(false),
            right_charging: Some(false),
            case_charging,
            left_battery: Some(74),
            right_battery: Some(65),
            case_battery,
        }
    }
}
