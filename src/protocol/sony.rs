#![allow(dead_code)]

pub const START_MARKER: u8 = 0x3E;
pub const END_MARKER: u8 = 0x3C;
pub const ESCAPE: u8 = 0x3D;
pub const DATA_MDR: u8 = 12;

pub const COMMAND_VPT_SET_PARAM: u8 = 0x48;
pub const COMMAND_NCASM_SET_PARAM: u8 = 0x68;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub data_type: u8,
    pub sequence: u8,
    pub payload: Vec<u8>,
}

pub fn encode_command_frame(sequence: u8, payload: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(7 + payload.len());
    body.push(DATA_MDR);
    body.push(sequence);
    body.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    body.extend_from_slice(payload);
    body.push(checksum(&body));

    let mut wire = Vec::with_capacity(body.len() + 2);
    wire.push(START_MARKER);
    escape_body(&body, &mut wire);
    wire.push(END_MARKER);
    wire
}

pub fn decode_frame(wire: &[u8]) -> Result<Frame, String> {
    if wire.len() < 9 {
        return Err("frame is too short".to_string());
    }
    if wire[0] != START_MARKER || wire[wire.len() - 1] != END_MARKER {
        return Err("missing start or end marker".to_string());
    }

    let body = unescape_body(&wire[1..wire.len() - 1])?;
    if body.len() < 7 {
        return Err("unescaped frame body is too short".to_string());
    }

    let expected_checksum = body[body.len() - 1];
    let actual_checksum = checksum(&body[..body.len() - 1]);
    if expected_checksum != actual_checksum {
        return Err(format!(
            "checksum mismatch: expected {expected_checksum:02X}, got {actual_checksum:02X}"
        ));
    }

    let payload_len = u32::from_be_bytes([body[2], body[3], body[4], body[5]]) as usize;
    if body.len() != 7 + payload_len {
        return Err(format!(
            "payload length mismatch: header says {payload_len}, body has {}",
            body.len().saturating_sub(7)
        ));
    }

    Ok(Frame {
        data_type: body[0],
        sequence: body[1],
        payload: body[6..body.len() - 1].to_vec(),
    })
}

pub fn ambient_payload(enabled: bool, level: u8, focus_on_voice: bool) -> Result<Vec<u8>, String> {
    if level > 19 {
        return Err("ambient level must be in 0..19".to_string());
    }

    let ambient_level = if enabled { level } else { 0 };
    let nc_asm_effect = if enabled { 0x11 } else { 0x00 };
    let dual_single_off = match ambient_level {
        0 => 0x00,
        1 => 0x01,
        _ => 0x02,
    };
    let asm_id = if focus_on_voice { 0x01 } else { 0x00 };

    Ok(vec![
        COMMAND_NCASM_SET_PARAM,
        0x02,
        nc_asm_effect,
        0x02,
        dual_single_off,
        0x01,
        asm_id,
        ambient_level,
    ])
}

pub fn vpt_payload(preset: &str) -> Result<Vec<u8>, String> {
    Ok(vec![COMMAND_VPT_SET_PARAM, 0x01, vpt_preset(preset)?])
}

pub fn sound_position_payload(position: &str) -> Result<Vec<u8>, String> {
    Ok(vec![COMMAND_VPT_SET_PARAM, 0x02, sound_position(position)?])
}

pub fn disable_effects_payloads() -> Vec<Vec<u8>> {
    vec![
        ambient_payload(false, 0, false).expect("static ambient payload is valid"),
        vpt_payload("off").expect("static vpt payload is valid"),
        sound_position_payload("off").expect("static sound position payload is valid"),
    ]
}

fn escape_body(body: &[u8], out: &mut Vec<u8>) {
    for byte in body {
        match *byte {
            END_MARKER => out.extend_from_slice(&[ESCAPE, 0x2C]),
            ESCAPE => out.extend_from_slice(&[ESCAPE, 0x2D]),
            START_MARKER => out.extend_from_slice(&[ESCAPE, 0x2E]),
            other => out.push(other),
        }
    }
}

fn unescape_body(body: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(body.len());
    let mut index = 0;

    while index < body.len() {
        if body[index] != ESCAPE {
            out.push(body[index]);
            index += 1;
            continue;
        }

        if index + 1 >= body.len() {
            return Err("dangling escape byte".to_string());
        }

        match body[index + 1] {
            0x2C => out.push(END_MARKER),
            0x2D => out.push(ESCAPE),
            0x2E => out.push(START_MARKER),
            other => return Err(format!("unknown escape sequence 3D {other:02X}")),
        }
        index += 2;
    }

    Ok(out)
}

fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte))
}

fn vpt_preset(value: &str) -> Result<u8, String> {
    match value {
        "off" => Ok(0x00),
        "outdoor_festival" => Ok(0x01),
        "arena" => Ok(0x02),
        "concert_hall" => Ok(0x03),
        "club" => Ok(0x04),
        _ => Err(format!("unknown VPT preset: {value}")),
    }
}

fn sound_position(value: &str) -> Result<u8, String> {
    match value {
        "off" => Ok(0x00),
        "front_left" => Ok(0x01),
        "front_right" => Ok(0x02),
        "front" => Ok(0x03),
        "rear_left" => Ok(0x11),
        "rear_right" => Ok(0x12),
        _ => Err(format!("unknown sound position: {value}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_round_trips_with_escaping() {
        let payload = [
            COMMAND_VPT_SET_PARAM,
            0x01,
            START_MARKER,
            ESCAPE,
            END_MARKER,
        ];
        let encoded = encode_command_frame(7, &payload);

        assert!(encoded.windows(2).any(|pair| pair == [ESCAPE, 0x2E]));
        assert!(encoded.windows(2).any(|pair| pair == [ESCAPE, 0x2D]));
        assert!(encoded.windows(2).any(|pair| pair == [ESCAPE, 0x2C]));

        let decoded = decode_frame(&encoded).unwrap();
        assert_eq!(decoded.data_type, DATA_MDR);
        assert_eq!(decoded.sequence, 7);
        assert_eq!(decoded.payload, payload);
    }

    #[test]
    fn builds_ambient_payload() {
        assert_eq!(
            ambient_payload(true, 12, true).unwrap(),
            vec![0x68, 0x02, 0x11, 0x02, 0x02, 0x01, 0x01, 12]
        );
    }

    #[test]
    fn rejects_invalid_ambient_level() {
        assert!(ambient_payload(true, 20, false).is_err());
    }

    #[test]
    fn builds_vpt_and_sound_position_payloads() {
        assert_eq!(vpt_payload("club").unwrap(), vec![0x48, 0x01, 0x04]);
        assert_eq!(
            sound_position_payload("rear_right").unwrap(),
            vec![0x48, 0x02, 0x12]
        );
    }
}
