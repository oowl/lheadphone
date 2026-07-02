use std::ffi::c_void;
use std::fs;
use std::io;
use std::os::raw::{c_int, c_long};
use std::time::{Duration, Instant};

const AF_BLUETOOTH: c_int = 31;
const SOCK_RAW: c_int = 3;
const BTPROTO_HCI: c_int = 1;
const SOL_SOCKET: c_int = 1;
const SO_RCVTIMEO: c_int = 20;
const SOL_HCI: c_int = 0;
const HCI_FILTER: c_int = 2;
const HCI_CHANNEL_RAW: u16 = 0;

const HCI_COMMAND_PKT: u8 = 0x01;
const HCI_EVENT_PKT: u8 = 0x04;
const EVT_CMD_COMPLETE: u8 = 0x0E;
const EVT_CMD_STATUS: u8 = 0x0F;
const EVT_LE_META_EVENT: u8 = 0x3E;
const EVT_LE_ADVERTISING_REPORT: u8 = 0x02;

const OGF_LE_CTL: u16 = 0x08;
const OCF_LE_SET_SCAN_PARAMETERS: u16 = 0x000B;
const OCF_LE_SET_SCAN_ENABLE: u16 = 0x000C;
const HCI_STATUS_COMMAND_DISALLOWED: u8 = 0x0C;

const APPLE_COMPANY_ID: u16 = 0x004C;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AirPodsAdvertisement {
    pub address: String,
    pub address_type: u8,
    pub rssi: i8,
    pub manufacturer_data: Vec<u8>,
}

#[repr(C)]
struct SockAddrHci {
    hci_family: u16,
    hci_dev: u16,
    hci_channel: u16,
}

#[repr(C)]
struct HciFilter {
    type_mask: u32,
    event_mask: [u32; 2],
    opcode: u16,
}

#[repr(C)]
struct TimeVal {
    tv_sec: c_long,
    tv_usec: c_long,
}

extern "C" {
    fn socket(domain: c_int, socket_type: c_int, protocol: c_int) -> c_int;
    fn bind(fd: c_int, addr: *const c_void, len: u32) -> c_int;
    fn setsockopt(
        fd: c_int,
        level: c_int,
        optname: c_int,
        optval: *const c_void,
        optlen: u32,
    ) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
    fn write(fd: c_int, buf: *const c_void, count: usize) -> isize;
    fn close(fd: c_int) -> c_int;
}

struct HciSocket {
    fd: c_int,
}

impl HciSocket {
    fn open(device_id: u16) -> Result<Self, String> {
        let fd = unsafe { socket(AF_BLUETOOTH, SOCK_RAW, BTPROTO_HCI) };
        if fd < 0 {
            return Err(format!("open HCI raw socket failed: {}", last_os_error()));
        }

        let socket = Self { fd };
        let addr = SockAddrHci {
            hci_family: AF_BLUETOOTH as u16,
            hci_dev: device_id,
            hci_channel: HCI_CHANNEL_RAW,
        };
        let result = unsafe {
            bind(
                socket.fd,
                (&addr as *const SockAddrHci).cast::<c_void>(),
                std::mem::size_of::<SockAddrHci>() as u32,
            )
        };
        if result < 0 {
            return Err(format!(
                "bind HCI hci{device_id} failed: {}",
                last_os_error()
            ));
        }

        socket.set_event_filter()?;
        socket.set_read_timeout(Duration::from_millis(250))?;
        Ok(socket)
    }

    fn set_event_filter(&self) -> Result<(), String> {
        let filter = HciFilter {
            type_mask: 1u32 << HCI_EVENT_PKT,
            event_mask: [u32::MAX, u32::MAX],
            opcode: 0,
        };
        self.set_sockopt(SOL_HCI, HCI_FILTER, &filter)
            .map_err(|error| format!("set HCI event filter failed: {error}"))
    }

    fn set_read_timeout(&self, timeout: Duration) -> Result<(), String> {
        let value = TimeVal {
            tv_sec: timeout.as_secs() as c_long,
            tv_usec: timeout.subsec_micros() as c_long,
        };
        self.set_sockopt(SOL_SOCKET, SO_RCVTIMEO, &value)
            .map_err(|error| format!("set HCI read timeout failed: {error}"))
    }

    fn set_sockopt<T>(&self, level: c_int, name: c_int, value: &T) -> Result<(), String> {
        let result = unsafe {
            setsockopt(
                self.fd,
                level,
                name,
                (value as *const T).cast::<c_void>(),
                std::mem::size_of::<T>() as u32,
            )
        };
        if result < 0 {
            Err(last_os_error())
        } else {
            Ok(())
        }
    }

    fn send_le_scan_parameters(&self) -> Result<(), String> {
        self.send_command(
            hci_opcode(OGF_LE_CTL, OCF_LE_SET_SCAN_PARAMETERS),
            &[0x00, 0x10, 0x00, 0x10, 0x00, 0x00, 0x00],
        )
    }

    fn set_le_scan_enabled(&self, enabled: bool) -> Result<(), String> {
        self.send_command(
            hci_opcode(OGF_LE_CTL, OCF_LE_SET_SCAN_ENABLE),
            &[u8::from(enabled), 0x00],
        )
    }

    fn send_command(&self, opcode: u16, params: &[u8]) -> Result<(), String> {
        if params.len() > u8::MAX as usize {
            return Err("HCI command parameters too long".to_string());
        }

        let mut packet = Vec::with_capacity(4 + params.len());
        packet.push(HCI_COMMAND_PKT);
        packet.extend_from_slice(&opcode.to_le_bytes());
        packet.push(params.len() as u8);
        packet.extend_from_slice(params);
        self.write_all(&packet)?;
        self.wait_for_command(opcode, Duration::from_secs(1))
    }

    fn write_all(&self, mut bytes: &[u8]) -> Result<(), String> {
        while !bytes.is_empty() {
            let written = unsafe { write(self.fd, bytes.as_ptr().cast::<c_void>(), bytes.len()) };
            if written < 0 {
                return Err(format!("write HCI packet failed: {}", last_os_error()));
            }
            if written == 0 {
                return Err("write HCI packet returned zero bytes".to_string());
            }
            bytes = &bytes[written as usize..];
        }
        Ok(())
    }

    fn wait_for_command(&self, opcode: u16, timeout: Duration) -> Result<(), String> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            match self.read_packet() {
                Ok(packet) => {
                    if let Some(status) = command_status(&packet, opcode) {
                        return if status == 0 {
                            Ok(())
                        } else {
                            Err(hci_command_status_error(opcode, status))
                        };
                    }
                }
                Err(error) if is_timeout_error(&error) => {}
                Err(error) => return Err(error),
            }
        }

        Err(format!("HCI command 0x{opcode:04X} timed out"))
    }

    fn read_packet(&self) -> Result<Vec<u8>, String> {
        let mut buffer = [0u8; 1024];
        let len = unsafe { read(self.fd, buffer.as_mut_ptr().cast::<c_void>(), buffer.len()) };
        if len < 0 {
            return Err(format!("read HCI packet failed: {}", last_os_error()));
        }
        Ok(buffer[..len as usize].to_vec())
    }
}

impl Drop for HciSocket {
    fn drop(&mut self) {
        unsafe {
            close(self.fd);
        }
    }
}

pub fn run_airpods_advertisement_scan(
    mut on_advertisement: impl FnMut(AirPodsAdvertisement),
) -> Result<(), String> {
    let device_id = default_hci_device_id().unwrap_or(0);
    let socket = HciSocket::open(device_id)?;

    configure_le_scan(&socket)?;

    let result = loop {
        match socket.read_packet() {
            Ok(packet) => {
                for advertisement in parse_airpods_advertisements(&packet) {
                    on_advertisement(advertisement);
                }
            }
            Err(error) if is_timeout_error(&error) => {}
            Err(error) => break Err(error),
        }
    };

    let _ = socket.set_le_scan_enabled(false);
    result
}

fn configure_le_scan(socket: &HciSocket) -> Result<(), String> {
    match socket.send_le_scan_parameters() {
        Ok(()) => {}
        Err(error)
            if is_command_disallowed_error(
                &error,
                hci_opcode(OGF_LE_CTL, OCF_LE_SET_SCAN_PARAMETERS),
            ) =>
        {
            let _ = socket.set_le_scan_enabled(false);
            socket.send_le_scan_parameters().map_err(|retry_error| {
                format!("{error}; retry after disabling scan failed: {retry_error}")
            })?;
        }
        Err(error) => return Err(error),
    }

    match socket.set_le_scan_enabled(true) {
        Ok(()) => Ok(()),
        Err(error)
            if is_command_disallowed_error(
                &error,
                hci_opcode(OGF_LE_CTL, OCF_LE_SET_SCAN_ENABLE),
            ) =>
        {
            Ok(())
        }
        Err(error) => Err(error),
    }
}

fn parse_airpods_advertisements(packet: &[u8]) -> Vec<AirPodsAdvertisement> {
    if packet.len() < 5
        || packet[0] != HCI_EVENT_PKT
        || packet[1] != EVT_LE_META_EVENT
        || packet[3] != EVT_LE_ADVERTISING_REPORT
    {
        return Vec::new();
    }

    let report_count = packet[4] as usize;
    let mut offset = 5usize;
    let mut advertisements = Vec::new();

    for _ in 0..report_count {
        if packet.len().saturating_sub(offset) < 10 {
            break;
        }

        let _event_type = packet[offset];
        let address_type = packet[offset + 1];
        let address = format_address(&packet[offset + 2..offset + 8]);
        let data_len = packet[offset + 8] as usize;
        offset += 9;

        if packet.len().saturating_sub(offset) < data_len + 1 {
            break;
        }

        let data = &packet[offset..offset + data_len];
        offset += data_len;
        let rssi = packet[offset] as i8;
        offset += 1;

        for (company, manufacturer_data) in manufacturer_data_entries(data) {
            if company == APPLE_COMPANY_ID
                && manufacturer_data.len() >= 2
                && manufacturer_data[0] == 0x07
                && manufacturer_data[1] == 0x19
            {
                advertisements.push(AirPodsAdvertisement {
                    address: address.clone(),
                    address_type,
                    rssi,
                    manufacturer_data,
                });
            }
        }
    }

    advertisements
}

fn manufacturer_data_entries(data: &[u8]) -> Vec<(u16, Vec<u8>)> {
    let mut offset = 0usize;
    let mut entries = Vec::new();
    while offset < data.len() {
        let len = data[offset] as usize;
        if len == 0 {
            break;
        }
        if data.len().saturating_sub(offset + 1) < len {
            break;
        }

        let field_type = data[offset + 1];
        let value = &data[offset + 2..offset + 1 + len];
        if field_type == 0xFF && value.len() >= 2 {
            entries.push((
                u16::from_le_bytes([value[0], value[1]]),
                value[2..].to_vec(),
            ));
        }
        offset += 1 + len;
    }

    entries
}

fn command_status(packet: &[u8], opcode: u16) -> Option<u8> {
    if packet.len() < 4 || packet[0] != HCI_EVENT_PKT {
        return None;
    }

    match packet[1] {
        EVT_CMD_COMPLETE if packet.len() >= 7 => {
            let returned_opcode = u16::from_le_bytes([packet[4], packet[5]]);
            (returned_opcode == opcode).then_some(packet[6])
        }
        EVT_CMD_STATUS if packet.len() >= 7 => {
            let returned_opcode = u16::from_le_bytes([packet[5], packet[6]]);
            (returned_opcode == opcode).then_some(packet[3])
        }
        _ => None,
    }
}

fn default_hci_device_id() -> Option<u16> {
    let env_value = std::env::var("LHEADPHONE_HCI_DEVICE").ok();
    if let Some(value) = env_value.as_deref() {
        return parse_hci_device_id(value);
    }

    let entries = fs::read_dir("/sys/class/bluetooth").ok()?;
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter_map(|name| parse_hci_device_id(&name))
        .min()
}

fn parse_hci_device_id(value: &str) -> Option<u16> {
    value
        .trim()
        .strip_prefix("hci")
        .unwrap_or_else(|| value.trim())
        .parse::<u16>()
        .ok()
}

fn format_address(raw_little_endian: &[u8]) -> String {
    raw_little_endian
        .iter()
        .rev()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

fn hci_opcode(ogf: u16, ocf: u16) -> u16 {
    (ogf << 10) | ocf
}

fn hci_command_status_error(opcode: u16, status: u8) -> String {
    format!("HCI command 0x{opcode:04X} failed status=0x{status:02X}")
}

fn is_command_disallowed_error(error: &str, opcode: u16) -> bool {
    error == hci_command_status_error(opcode, HCI_STATUS_COMMAND_DISALLOWED)
}

fn is_timeout_error(error: &str) -> bool {
    error.contains("Resource temporarily unavailable")
        || error.contains("timed out")
        || error.contains("would block")
        || error.contains("WouldBlock")
}

fn last_os_error() -> String {
    io::Error::last_os_error().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_airpods_apple_manufacturer_advertisement() {
        let packet = [
            0x04, 0x3e, 0x1e, 0x02, 0x01, 0x00, 0x01, 0xff, 0xee, 0xdd, 0xcc, 0xbb, 0xaa, 0x12,
            0x02, 0x01, 0x06, 0x0e, 0xff, 0x4c, 0x00, 0x07, 0x19, 0x01, 0x24, 0x20, 0x00, 0x87,
            0x05, 0x00, 0x00, 0x05, 0xc3,
        ];

        let advertisements = parse_airpods_advertisements(&packet);
        assert_eq!(advertisements.len(), 1);
        assert_eq!(advertisements[0].address, "AA:BB:CC:DD:EE:FF");
        assert_eq!(
            advertisements[0].manufacturer_data,
            vec![0x07, 0x19, 0x01, 0x24, 0x20, 0x00, 0x87, 0x05, 0x00, 0x00, 0x05]
        );
    }

    #[test]
    fn parses_hci_device_names() {
        assert_eq!(parse_hci_device_id("hci0"), Some(0));
        assert_eq!(parse_hci_device_id("1"), Some(1));
    }

    #[test]
    fn identifies_command_disallowed_errors() {
        let scan_parameters_opcode = hci_opcode(OGF_LE_CTL, OCF_LE_SET_SCAN_PARAMETERS);
        assert!(is_command_disallowed_error(
            "HCI command 0x200B failed status=0x0C",
            scan_parameters_opcode
        ));
        assert!(!is_command_disallowed_error(
            "HCI command 0x200C failed status=0x0C",
            scan_parameters_opcode
        ));
    }
}
