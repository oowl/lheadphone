#![allow(dead_code)]

use super::airpods_crypto::{aes128_decrypt_block, verify_rpa};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseMode {
    Off,
    Anc,
    Transparency,
    Adaptive,
}

impl NoiseMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Anc => "anc",
            Self::Transparency => "transparency",
            Self::Adaptive => "adaptive",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "off" => Some(Self::Off),
            "anc" | "noise_cancellation" => Some(Self::Anc),
            "transparency" => Some(Self::Transparency),
            "adaptive" => Some(Self::Adaptive),
            _ => None,
        }
    }

    fn command_value(self) -> u8 {
        match self {
            Self::Off => 0x01,
            Self::Anc => 0x02,
            Self::Transparency => 0x03,
            Self::Adaptive => 0x04,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatteryComponent {
    Left,
    Right,
    Case,
    Unknown(u8),
}

impl BatteryComponent {
    pub fn from_byte(value: u8) -> Self {
        match value {
            0x04 => Self::Left,
            0x02 => Self::Right,
            0x08 => Self::Case,
            other => Self::Unknown(other),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Case => "case",
            Self::Unknown(_) => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatteryStatus {
    Charging,
    Discharging,
    Disconnected,
    OptimizedCharging,
    Unknown(u8),
}

impl BatteryStatus {
    pub fn from_byte(value: u8) -> Self {
        match value {
            0x01 => Self::Charging,
            0x02 => Self::Discharging,
            0x04 => Self::Disconnected,
            0x05 => Self::OptimizedCharging,
            other => Self::Unknown(other),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Charging => "charging",
            Self::Discharging => "discharging",
            Self::Disconnected => "disconnected",
            Self::OptimizedCharging => "optimized_charging",
            Self::Unknown(_) => "unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatteryEntry {
    pub component: BatteryComponent,
    pub level: u8,
    pub status: BatteryStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BleAdvertisement {
    pub paired: bool,
    pub model_id: u16,
    pub model_name: &'static str,
    pub color: &'static str,
    pub connection_state: &'static str,
    pub encrypted: bool,
    pub address_verified: bool,
    pub primary_left: bool,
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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BleKeySet {
    pub irk: Option<Vec<u8>>,
    pub enc_key: Option<Vec<u8>>,
}

impl BleKeySet {
    pub fn from_materials(keys: &[BleKeyMaterial]) -> Self {
        let mut key_set = Self::default();
        for key in keys {
            match key.key_type {
                0x01 if key.value.len() == 16 => key_set.irk = Some(key.value.clone()),
                0x04 if key.value.len() == 16 => key_set.enc_key = Some(key.value.clone()),
                _ => {}
            }
        }
        key_set
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInformation {
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BleKeyMaterial {
    pub key_type: u8,
    pub value: Vec<u8>,
}

impl BleKeyMaterial {
    pub fn kind(&self) -> &'static str {
        ble_key_kind(self.key_type)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemPressType {
    Single,
    Double,
    Triple,
    Long,
    Unknown(u8),
}

impl StemPressType {
    pub fn from_byte(value: u8) -> Self {
        match value {
            0x05 => Self::Single,
            0x06 => Self::Double,
            0x07 => Self::Triple,
            0x08 => Self::Long,
            other => Self::Unknown(other),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::Double => "double",
            Self::Triple => "triple",
            Self::Long => "long",
            Self::Unknown(_) => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudSide {
    Left,
    Right,
    Unknown(u8),
}

impl BudSide {
    pub fn from_byte(value: u8) -> Self {
        match value {
            0x01 => Self::Left,
            0x02 => Self::Right,
            other => Self::Unknown(other),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Unknown(_) => "unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemPress {
    pub press_type: StemPressType,
    pub side: BudSide,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AacpEvent {
    Battery(Vec<BatteryEntry>),
    EarDetection {
        primary: &'static str,
        secondary: &'static str,
    },
    DeviceInformation(DeviceInformation),
    BleKeys(Vec<BleKeyMaterial>),
    StemPress(StemPress),
    ConversationAwareness {
        level: u8,
        state: &'static str,
    },
    Control {
        identifier: u8,
        data: Vec<u8>,
    },
    Unknown {
        opcode: u16,
        payload: Vec<u8>,
    },
}

pub const HANDSHAKE: [u8; 16] = [
    0x00, 0x00, 0x04, 0x00, 0x01, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

pub const FEATURE_FLAGS: [u8; 14] = [
    0x04, 0x00, 0x04, 0x00, 0x4D, 0x00, 0xD7, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

pub const NOTIFICATION_REQUEST: [u8; 10] =
    [0x04, 0x00, 0x04, 0x00, 0x0F, 0x00, 0xFF, 0xFF, 0xFF, 0xFF];

pub fn aacp_packet(opcode: u16, payload: &[u8]) -> Vec<u8> {
    let mut packet = vec![0x04, 0x00, 0x04, 0x00];
    packet.extend_from_slice(&opcode.to_le_bytes());
    packet.extend_from_slice(payload);
    packet
}

pub fn request_ble_keys_packet() -> Vec<u8> {
    aacp_packet(0x30, &[0x05, 0x00])
}

pub fn control_command_packet(
    identifier: u8,
    data1: u8,
    data2: u8,
    data3: u8,
    data4: u8,
) -> Vec<u8> {
    aacp_packet(0x09, &[identifier, data1, data2, data3, data4])
}

pub fn set_noise_mode_packet(mode: NoiseMode) -> Vec<u8> {
    control_command_packet(0x0D, mode.command_value(), 0x00, 0x00, 0x00)
}

pub fn set_conversation_awareness_packet(enabled: bool) -> Vec<u8> {
    control_command_packet(0x28, bool_command(enabled), 0x00, 0x00, 0x00)
}

pub fn set_ear_detection_packet(enabled: bool) -> Vec<u8> {
    control_command_packet(0x0A, bool_command(enabled), 0x00, 0x00, 0x00)
}

pub fn owns_connection_packet(owns: bool) -> Vec<u8> {
    control_command_packet(0x06, u8::from(owns), 0x00, 0x00, 0x00)
}

pub fn rename_packet(name: &str) -> Vec<u8> {
    let bytes = name.as_bytes();
    let name_len = bytes.len().min(u8::MAX as usize);
    let mut payload = vec![0x01, name_len as u8, 0x00];
    payload.extend_from_slice(&bytes[..name_len]);
    aacp_packet(0x1A, &payload)
}

pub fn is_airpods_manufacturer_data(data: &[u8]) -> bool {
    data.len() >= 2 && data[0] == 0x07 && data[1] == 0x19
}

pub fn parse_ble_advertisement(data: &[u8]) -> Option<BleAdvertisement> {
    parse_plain_ble_advertisement(data, false)
}

pub fn parse_ble_advertisement_with_keys(
    address: &str,
    data: &[u8],
    keys: &BleKeySet,
) -> Option<BleAdvertisement> {
    if data.len() < 11 || !is_airpods_manufacturer_data(data) {
        return None;
    }

    let address_verified = if let Some(irk) = keys.irk.as_deref() {
        if !verify_rpa(address, irk) {
            return None;
        }
        true
    } else {
        false
    };

    if let Some(enc_key) = keys.enc_key.as_deref() {
        if let Some(encrypted_block) = data.get(data.len().saturating_sub(16)..data.len()) {
            if let Some(decrypted) = aes128_decrypt_block(enc_key, encrypted_block) {
                if let Some(advertisement) =
                    parse_encrypted_ble_advertisement(data, &decrypted, address_verified)
                {
                    return Some(advertisement);
                }
            }
        }
    }

    parse_plain_ble_advertisement(data, address_verified)
}

fn parse_plain_ble_advertisement(data: &[u8], address_verified: bool) -> Option<BleAdvertisement> {
    if data.len() < 11 || !is_airpods_manufacturer_data(data) {
        return None;
    }

    let model_id = u16::from_be_bytes([data[3], data[4]]);
    let status = data[5];
    let batteries = data[6];
    let case_and_flags = data[7];
    let primary_left = status & 0x20 != 0;
    let this_in_case = status & 0x40 != 0;
    let flipped = !primary_left;
    let in_ear_flipped = flipped ^ this_in_case;
    let left_battery_nibble = if flipped {
        (batteries >> 4) & 0x0F
    } else {
        batteries & 0x0F
    };
    let right_battery_nibble = if flipped {
        batteries & 0x0F
    } else {
        (batteries >> 4) & 0x0F
    };
    let flags = (case_and_flags >> 4) & 0x0F;

    Some(BleAdvertisement {
        paired: data[2] == 0x01,
        model_id,
        model_name: model_name(model_id),
        color: color_name(data[9]),
        connection_state: connection_state(data[10]),
        encrypted: false,
        address_verified,
        primary_left,
        lid_open: Some(data[8] & 0x08 == 0),
        left_in_ear: Some(if in_ear_flipped {
            status & 0x08 != 0
        } else {
            status & 0x02 != 0
        }),
        right_in_ear: Some(if in_ear_flipped {
            status & 0x02 != 0
        } else {
            status & 0x08 != 0
        }),
        left_charging: Some(if flipped {
            flags & 0x02 != 0
        } else {
            flags & 0x01 != 0
        }),
        right_charging: Some(if flipped {
            flags & 0x01 != 0
        } else {
            flags & 0x02 != 0
        }),
        case_charging: Some(flags & 0x04 != 0),
        left_battery: battery_nibble_to_percent(left_battery_nibble),
        right_battery: battery_nibble_to_percent(right_battery_nibble),
        case_battery: battery_nibble_to_percent(case_and_flags & 0x0F),
    })
}

fn parse_encrypted_ble_advertisement(
    data: &[u8],
    decrypted: &[u8; 16],
    address_verified: bool,
) -> Option<BleAdvertisement> {
    if data.len() < 11 || !is_airpods_manufacturer_data(data) {
        return None;
    }

    let model_id = u16::from_be_bytes([data[3], data[4]]);
    let status = data[5];
    let primary_left = status & 0x20 != 0;
    let this_in_case = status & 0x40 != 0;
    let flipped = !primary_left;
    let in_ear_flipped = flipped ^ this_in_case;
    let left_raw = if flipped { decrypted[2] } else { decrypted[1] };
    let right_raw = if flipped { decrypted[1] } else { decrypted[2] };
    let case_raw = decrypted[3];

    Some(BleAdvertisement {
        paired: data[2] == 0x01,
        model_id,
        model_name: model_name(model_id),
        color: color_name(data[9]),
        connection_state: connection_state(data[10]),
        encrypted: true,
        address_verified,
        primary_left,
        lid_open: Some(data[8] & 0x08 == 0),
        left_in_ear: Some(if in_ear_flipped {
            status & 0x08 != 0
        } else {
            status & 0x02 != 0
        }),
        right_in_ear: Some(if in_ear_flipped {
            status & 0x02 != 0
        } else {
            status & 0x08 != 0
        }),
        left_charging: battery_byte_to_charging(left_raw),
        right_charging: battery_byte_to_charging(right_raw),
        case_charging: battery_byte_to_charging(case_raw),
        left_battery: battery_byte_to_percent(left_raw),
        right_battery: battery_byte_to_percent(right_raw),
        case_battery: battery_byte_to_percent(case_raw),
    })
}

pub fn parse_battery_notification(packet: &[u8]) -> Option<Vec<BatteryEntry>> {
    let (opcode, payload) = packet_parts(packet)?;
    if opcode != 0x04 || payload.is_empty() {
        return None;
    }

    let count = payload[0] as usize;
    let mut entries = Vec::with_capacity(count);
    let mut offset = 1;
    for _ in 0..count {
        if offset + 5 > payload.len() {
            break;
        }

        entries.push(BatteryEntry {
            component: BatteryComponent::from_byte(payload[offset]),
            level: payload[offset + 2],
            status: BatteryStatus::from_byte(payload[offset + 3]),
        });
        offset += 5;
    }

    Some(entries)
}

pub fn parse_ear_detection(packet: &[u8]) -> Option<(&'static str, &'static str)> {
    let (opcode, payload) = packet_parts(packet)?;
    if opcode != 0x06 || payload.len() < 2 {
        return None;
    }

    Some((pod_status(payload[0]), pod_status(payload[1])))
}

pub fn parse_packet(packet: &[u8]) -> Option<AacpEvent> {
    let (opcode, payload) = packet_parts(packet)?;

    match opcode {
        0x04 => parse_battery_notification(packet).map(AacpEvent::Battery),
        0x06 => parse_ear_detection(packet)
            .map(|(primary, secondary)| AacpEvent::EarDetection { primary, secondary }),
        0x09 => payload.first().map(|identifier| AacpEvent::Control {
            identifier: *identifier,
            data: payload.get(1..).unwrap_or(&[]).to_vec(),
        }),
        0x19 => parse_stem_press(payload).map(AacpEvent::StemPress),
        0x1D => Some(AacpEvent::DeviceInformation(parse_device_information(
            payload,
        ))),
        0x31 => Some(AacpEvent::BleKeys(parse_ble_keys(payload))),
        0x4B => parse_conversation_awareness(payload)
            .map(|(level, state)| AacpEvent::ConversationAwareness { level, state }),
        _ => Some(AacpEvent::Unknown {
            opcode,
            payload: payload.to_vec(),
        }),
    }
}

pub fn opcode(packet: &[u8]) -> Option<u16> {
    packet_parts(packet).map(|(opcode, _)| opcode)
}

fn packet_parts(packet: &[u8]) -> Option<(u16, &[u8])> {
    if packet.len() < 6 || packet[0..4] != [0x04, 0x00, 0x04, 0x00] {
        return None;
    }
    Some((u16::from_le_bytes([packet[4], packet[5]]), &packet[6..]))
}

fn parse_stem_press(payload: &[u8]) -> Option<StemPress> {
    if payload.len() < 2 {
        return None;
    }

    Some(StemPress {
        press_type: StemPressType::from_byte(payload[payload.len() - 2]),
        side: BudSide::from_byte(payload[payload.len() - 1]),
    })
}

fn parse_device_information(payload: &[u8]) -> DeviceInformation {
    let fields = payload
        .split(|byte| *byte == 0)
        .filter_map(|field| {
            let trimmed = field
                .iter()
                .copied()
                .filter(|byte| byte.is_ascii_graphic() || *byte == b' ')
                .collect::<Vec<_>>();
            if trimmed.is_empty() {
                None
            } else {
                Some(String::from_utf8_lossy(&trimmed).trim().to_string())
            }
        })
        .filter(|field| !field.is_empty())
        .collect();

    DeviceInformation { fields }
}

fn parse_ble_keys(payload: &[u8]) -> Vec<BleKeyMaterial> {
    if let Some(keys) = parse_counted_ble_keys(payload) {
        return keys;
    }

    parse_legacy_ble_keys(payload)
}

fn parse_counted_ble_keys(payload: &[u8]) -> Option<Vec<BleKeyMaterial>> {
    if payload.is_empty() {
        return Some(Vec::new());
    }

    let expected_count = payload[0] as usize;
    if expected_count == 0 {
        return (payload.len() == 1).then(Vec::new);
    }

    let mut keys = Vec::with_capacity(expected_count);
    let mut offset = 1;

    for _ in 0..expected_count {
        if payload.len().saturating_sub(offset) < 4 {
            return None;
        }

        let key_type = payload[offset];
        let value_len = u16::from_le_bytes([payload[offset + 2], payload[offset + 3]]) as usize;
        offset += 4;

        if payload.len().saturating_sub(offset) < value_len {
            return None;
        }

        keys.push(BleKeyMaterial {
            key_type,
            value: payload[offset..offset + value_len].to_vec(),
        });
        offset += value_len;
    }

    (offset == payload.len()).then_some(keys)
}

fn parse_legacy_ble_keys(payload: &[u8]) -> Vec<BleKeyMaterial> {
    let mut keys = Vec::new();
    let mut offset = 0;
    while offset < payload.len() {
        let key_type = payload[offset];
        let remaining = payload.len().saturating_sub(offset + 1);
        let value_len = remaining.min(16);
        if value_len == 0 {
            keys.push(BleKeyMaterial {
                key_type,
                value: Vec::new(),
            });
            break;
        }

        keys.push(BleKeyMaterial {
            key_type,
            value: payload[offset + 1..offset + 1 + value_len].to_vec(),
        });
        offset += 1 + value_len;
    }

    keys
}

fn ble_key_kind(key_type: u8) -> &'static str {
    match key_type {
        0x01 => "IRK",
        0x04 => "ENC_KEY",
        _ => "unknown",
    }
}

fn parse_conversation_awareness(payload: &[u8]) -> Option<(u8, &'static str)> {
    let level = *payload.last()?;
    Some((level, conversation_awareness_state(level)))
}

pub fn model_name(model_id: u16) -> &'static str {
    match model_id {
        0x0220 => "AirPods 1",
        0x0F20 => "AirPods 2",
        0x1320 => "AirPods 3",
        0x1920 => "AirPods 4",
        0x1B20 => "AirPods 4 ANC",
        0x0A20 => "AirPods Max",
        0x1F20 => "AirPods Max USB-C",
        0x0E20 => "AirPods Pro",
        0x1420 => "AirPods Pro 2 Lightning",
        0x2420 => "AirPods Pro 2 USB-C",
        _ => "AirPods",
    }
}

pub fn connection_state(value: u8) -> &'static str {
    match value {
        0x00 => "disconnected",
        0x04 => "idle",
        0x05 => "music",
        0x06 => "call",
        0x07 => "ringing",
        0x09 => "hanging_up",
        _ => "unknown",
    }
}

pub fn color_name(value: u8) -> &'static str {
    match value {
        0x00 => "white",
        0x01 => "black",
        0x02 => "red",
        0x03 => "blue",
        0x04 => "pink",
        0x05 => "gray",
        0x06 => "silver",
        0x07 => "gold",
        0x08 => "rose_gold",
        0x09 => "space_gray",
        0x0A => "dark_blue",
        _ => "unknown",
    }
}

fn bool_command(enabled: bool) -> u8 {
    if enabled {
        0x01
    } else {
        0x02
    }
}

fn battery_nibble_to_percent(value: u8) -> Option<u8> {
    match value {
        0x00..=0x09 => Some(value * 10),
        0x0A..=0x0E => Some(100),
        0x0F => None,
        _ => None,
    }
}

fn battery_byte_to_percent(value: u8) -> Option<u8> {
    let level = value & 0x7F;
    (level <= 100).then_some(level)
}

fn battery_byte_to_charging(value: u8) -> Option<bool> {
    battery_byte_to_percent(value).map(|_| value & 0x80 != 0)
}

fn pod_status(value: u8) -> &'static str {
    match value {
        0x00 => "in_ear",
        0x01 => "out_of_ear",
        0x02 => "in_case",
        _ => "unknown",
    }
}

fn conversation_awareness_state(level: u8) -> &'static str {
    match level {
        0x01 | 0x02 => "speaking",
        0x03..=0x07 => "transition",
        0x08 | 0x09 => "normal",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_noise_mode_packet() {
        assert_eq!(
            set_noise_mode_packet(NoiseMode::Anc),
            vec![0x04, 0x00, 0x04, 0x00, 0x09, 0x00, 0x0D, 0x02, 0x00, 0x00, 0x00]
        );
    }

    #[test]
    fn builds_request_keys_packet() {
        assert_eq!(
            request_ble_keys_packet(),
            vec![0x04, 0x00, 0x04, 0x00, 0x30, 0x00, 0x05, 0x00]
        );
    }

    #[test]
    fn exposes_bootstrap_packets() {
        assert_eq!(HANDSHAKE.len(), 16);
        assert_eq!(
            &HANDSHAKE[0..8],
            &[0x00, 0x00, 0x04, 0x00, 0x01, 0x00, 0x02, 0x00]
        );
        assert_eq!(
            FEATURE_FLAGS,
            [0x04, 0x00, 0x04, 0x00, 0x4D, 0x00, 0xD7, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,]
        );
        assert_eq!(
            NOTIFICATION_REQUEST,
            [0x04, 0x00, 0x04, 0x00, 0x0F, 0x00, 0xFF, 0xFF, 0xFF, 0xFF]
        );
        assert_eq!(
            owns_connection_packet(true),
            vec![0x04, 0x00, 0x04, 0x00, 0x09, 0x00, 0x06, 0x01, 0x00, 0x00, 0x00]
        );
    }

    #[test]
    fn parses_battery_notification() {
        let packet = [
            0x04, 0x00, 0x04, 0x00, 0x04, 0x00, 0x02, 0x04, 0x01, 80, 0x02, 0x01, 0x02, 0x01, 90,
            0x01, 0x01,
        ];

        let entries = parse_battery_notification(&packet).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].component, BatteryComponent::Left);
        assert_eq!(entries[0].status, BatteryStatus::Discharging);
        assert_eq!(entries[1].component, BatteryComponent::Right);
        assert_eq!(entries[1].status, BatteryStatus::Charging);
        assert_eq!(entries[0].component.as_str(), "left");
        assert_eq!(entries[0].status.as_str(), "discharging");
    }

    #[test]
    fn parses_ear_detection_notification() {
        let packet = [0x04, 0x00, 0x04, 0x00, 0x06, 0x00, 0x00, 0x02];
        assert_eq!(parse_ear_detection(&packet), Some(("in_ear", "in_case")));
        assert_eq!(
            parse_packet(&packet),
            Some(AacpEvent::EarDetection {
                primary: "in_ear",
                secondary: "in_case",
            })
        );
    }

    #[test]
    fn parses_device_information_event() {
        let mut packet = vec![0x04, 0x00, 0x04, 0x00, 0x1D, 0x00];
        packet.extend_from_slice(b"OwlPods\0A2698\0Apple\0");

        assert_eq!(
            parse_packet(&packet),
            Some(AacpEvent::DeviceInformation(DeviceInformation {
                fields: vec![
                    "OwlPods".to_string(),
                    "A2698".to_string(),
                    "Apple".to_string()
                ],
            }))
        );
    }

    #[test]
    fn parses_ble_keys_event() {
        let mut packet = vec![
            0x04, 0x00, 0x04, 0x00, 0x31, 0x00, 0x02, 0x01, 0x00, 0x10, 0x00,
        ];
        packet.extend_from_slice(&[0xAA; 16]);
        packet.extend_from_slice(&[0x04, 0x00, 0x10, 0x00]);
        packet.extend_from_slice(&[0xBB; 16]);

        assert_eq!(
            parse_packet(&packet),
            Some(AacpEvent::BleKeys(vec![
                BleKeyMaterial {
                    key_type: 0x01,
                    value: vec![0xAA; 16],
                },
                BleKeyMaterial {
                    key_type: 0x04,
                    value: vec![0xBB; 16],
                },
            ]))
        );
    }

    #[test]
    fn parses_legacy_ble_keys_event() {
        let mut packet = vec![0x04, 0x00, 0x04, 0x00, 0x31, 0x00, 0x01];
        packet.extend_from_slice(&[0xAA; 16]);
        packet.push(0x04);
        packet.extend_from_slice(&[0xBB; 16]);

        assert_eq!(
            parse_packet(&packet),
            Some(AacpEvent::BleKeys(vec![
                BleKeyMaterial {
                    key_type: 0x01,
                    value: vec![0xAA; 16],
                },
                BleKeyMaterial {
                    key_type: 0x04,
                    value: vec![0xBB; 16],
                },
            ]))
        );
    }

    #[test]
    fn parses_stem_press_event() {
        let packet = [0x04, 0x00, 0x04, 0x00, 0x19, 0x00, 0x06, 0x02];
        assert_eq!(
            parse_packet(&packet),
            Some(AacpEvent::StemPress(StemPress {
                press_type: StemPressType::Double,
                side: BudSide::Right,
            }))
        );
    }

    #[test]
    fn parses_conversation_awareness_event() {
        let packet = [0x04, 0x00, 0x04, 0x00, 0x4B, 0x00, 0x02, 0x00, 0x01, 0x08];
        assert_eq!(
            parse_packet(&packet),
            Some(AacpEvent::ConversationAwareness {
                level: 0x08,
                state: "normal",
            })
        );
    }

    #[test]
    fn parses_plain_ble_advertisement() {
        let data = [
            0x07, 0x19, 0x01, 0x24, 0x20, 0x00, 0x87, 0x05, 0x00, 0x00, 0x05,
        ];
        let parsed = parse_ble_advertisement(&data).unwrap();
        assert!(parsed.paired);
        assert_eq!(parsed.model_name, "AirPods Pro 2 USB-C");
        assert_eq!(parsed.left_battery, Some(80));
        assert_eq!(parsed.right_battery, Some(70));
        assert_eq!(parsed.case_battery, Some(50));
        assert_eq!(parsed.connection_state, "music");
    }

    #[test]
    fn parses_ble_in_ear_using_linux_mapping() {
        let data = [
            0x07, 0x19, 0x01, 0x24, 0x20, 0x08, 0x87, 0x05, 0x00, 0x00, 0x05,
        ];
        let parsed = parse_ble_advertisement(&data).unwrap();
        assert_eq!(parsed.left_in_ear, Some(true));
        assert_eq!(parsed.right_in_ear, Some(false));
    }

    #[test]
    fn encrypted_ble_ignores_unknown_case_charging_flag() {
        let data = [
            0x07, 0x19, 0x01, 0x24, 0x20, 0x20, 0x00, 0x00, 0x00, 0x00, 0x05,
        ];
        let mut decrypted = [0u8; 16];
        decrypted[1] = 68;
        decrypted[2] = 59;
        decrypted[3] = 0xFF;

        let parsed = parse_encrypted_ble_advertisement(&data, &decrypted, true).unwrap();

        assert_eq!(parsed.left_battery, Some(68));
        assert_eq!(parsed.right_battery, Some(59));
        assert_eq!(parsed.case_battery, None);
        assert_eq!(parsed.case_charging, None);
    }
}
