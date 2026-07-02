use std::time::{Duration, Instant};

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;

const SYSTEM_BUS_SOCKET: &str = "/run/dbus/system_bus_socket";
const BLUEZ_DESTINATION: &str = "org.bluez";
const BLUEZ_ROOT: &str = "/";
const DBUS_DESTINATION: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const DBUS_INTERFACE: &str = "org.freedesktop.DBus";
const OBJECT_MANAGER_INTERFACE: &str = "org.freedesktop.DBus.ObjectManager";
const ADAPTER_INTERFACE: &str = "org.bluez.Adapter1";
const DEVICE_INTERFACE: &str = "org.bluez.Device1";
const AACP_UUID: &str = "74ec2172-0bad-4d01-8f77-997b2be0722a";

const MSG_METHOD_CALL: u8 = 1;
const MSG_METHOD_RETURN: u8 = 2;
const MSG_ERROR: u8 = 3;
const MSG_SIGNAL: u8 = 4;

const FIELD_PATH: u8 = 1;
const FIELD_INTERFACE: u8 = 2;
const FIELD_MEMBER: u8 = 3;
const FIELD_ERROR_NAME: u8 = 4;
const FIELD_REPLY_SERIAL: u8 = 5;
const FIELD_DESTINATION: u8 = 6;
const FIELD_SIGNATURE: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BluetoothDeviceKind {
    AirPods,
    Sony,
    Headphones,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothDevice {
    pub mac: String,
    pub name: String,
    pub kind: BluetoothDeviceKind,
    pub connected: bool,
    pub paired: bool,
    pub airpods_manufacturer_data: Option<Vec<u8>>,
}

#[derive(Debug)]
struct BluezObject {
    path: String,
    interfaces: Vec<BluezInterface>,
}

#[derive(Debug)]
struct BluezInterface {
    name: String,
    properties: Vec<BluezProperty>,
}

#[derive(Debug)]
struct BluezProperty {
    name: String,
    value: DbusValue,
}

#[derive(Debug, Clone)]
enum DbusValue {
    String(String),
    Bool(bool),
    U32(u32),
    StringArray(Vec<String>),
    Bytes(Vec<u8>),
    ManufacturerData(Vec<(u16, Vec<u8>)>),
    Other,
}

#[derive(Debug)]
struct DbusMessage {
    message_type: u8,
    reply_serial: Option<u32>,
    error_name: Option<String>,
    path: Option<String>,
    interface: Option<String>,
    member: Option<String>,
    body: Vec<u8>,
    little_endian: bool,
}

#[derive(Debug, Default)]
struct DbusHeaderFields {
    reply_serial: Option<u32>,
    error_name: Option<String>,
    path: Option<String>,
    interface: Option<String>,
    member: Option<String>,
}

pub fn scan_headphones(timeout: Duration) -> Result<Vec<BluetoothDevice>, String> {
    let mut client = DbusClient::connect_system()?;
    client.add_bluez_signal_matches()?;
    let initial_objects = client.get_managed_objects()?;
    let adapter_paths = adapter_paths(&initial_objects);

    let mut discovery_adapters = Vec::new();
    let mut stop_adapters = Vec::new();
    for path in &adapter_paths {
        if let Err(error) = client.set_discovery_filter(path) {
            eprintln!("BlueZ SetDiscoveryFilter failed for {path}: {error}");
        }
        match client.call_no_body(BLUEZ_DESTINATION, path, ADAPTER_INTERFACE, "StartDiscovery") {
            Ok(()) => {
                discovery_adapters.push(path.clone());
                stop_adapters.push(path.clone());
            }
            Err(error) if error.contains("org.bluez.Error.InProgress") => {
                discovery_adapters.push(path.clone());
            }
            Err(error) => {
                eprintln!("BlueZ StartDiscovery failed for {path}: {error}");
            }
        }
    }

    let objects = if discovery_adapters.is_empty() {
        initial_objects
    } else {
        let signal_objects = client.collect_bluez_signal_objects(timeout);
        let discovered = client.get_managed_objects();
        for path in &stop_adapters {
            if let Err(error) =
                client.call_no_body(BLUEZ_DESTINATION, path, ADAPTER_INTERFACE, "StopDiscovery")
            {
                eprintln!("BlueZ StopDiscovery failed for {path}: {error}");
            }
        }
        let mut objects = initial_objects;
        merge_bluez_objects(&mut objects, signal_objects);
        merge_bluez_objects(&mut objects, discovered?);
        objects
    };

    let mut devices = objects
        .iter()
        .filter_map(bluetooth_device_from_object)
        .filter(is_supported_headphone)
        .collect::<Vec<_>>();

    dedupe_devices(&mut devices);
    devices.sort_by(|left, right| device_sort_key(left).cmp(&device_sort_key(right)));
    Ok(devices)
}

fn merge_bluez_objects(objects: &mut Vec<BluezObject>, discovered: Vec<BluezObject>) {
    for object in discovered {
        if let Some(existing) = objects
            .iter_mut()
            .find(|existing| existing.path == object.path)
        {
            merge_bluez_object(existing, object);
        } else {
            objects.push(object);
        }
    }
}

fn merge_bluez_object(existing: &mut BluezObject, update: BluezObject) {
    for interface in update.interfaces {
        if let Some(existing_interface) = existing
            .interfaces
            .iter_mut()
            .find(|candidate| candidate.name == interface.name)
        {
            merge_bluez_properties(existing_interface, interface.properties);
        } else {
            existing.interfaces.push(interface);
        }
    }
}

fn merge_bluez_properties(interface: &mut BluezInterface, properties: Vec<BluezProperty>) {
    for property in properties {
        if let Some(existing_property) = interface
            .properties
            .iter_mut()
            .find(|candidate| candidate.name == property.name)
        {
            *existing_property = property;
        } else {
            interface.properties.push(property);
        }
    }
}

fn adapter_paths(objects: &[BluezObject]) -> Vec<String> {
    objects
        .iter()
        .filter(|object| object.interface(ADAPTER_INTERFACE).is_some())
        .map(|object| object.path.clone())
        .collect()
}

fn bluetooth_device_from_object(object: &BluezObject) -> Option<BluetoothDevice> {
    let device = object.interface(DEVICE_INTERFACE)?;
    let mac = device
        .string("Address")
        .or_else(|| mac_from_bluez_path(&object.path))?;
    let name = device
        .string("Alias")
        .or_else(|| device.string("Name"))
        .unwrap_or_else(|| mac.clone());
    let uuids = device.string_array("UUIDs").unwrap_or_default();
    let icon = device.string("Icon").unwrap_or_default();
    let manufacturer_data = device
        .manufacturer_data("ManufacturerData")
        .unwrap_or_default();
    let kind = classify_device(&name, &icon, &uuids, &manufacturer_data);

    Some(BluetoothDevice {
        mac,
        name,
        kind,
        connected: device.bool("Connected").unwrap_or(false),
        paired: device.bool("Paired").unwrap_or(false),
        airpods_manufacturer_data: manufacturer_data
            .iter()
            .find(|(company, data)| *company == 0x004c && is_airpods_manufacturer_data(data))
            .map(|(_, data)| data.clone()),
    })
}

fn classify_device(
    name: &str,
    icon: &str,
    uuids: &[String],
    manufacturer_data: &[(u16, Vec<u8>)],
) -> BluetoothDeviceKind {
    if is_airpods(name, uuids, manufacturer_data) {
        BluetoothDeviceKind::AirPods
    } else if is_sony(name) {
        BluetoothDeviceKind::Sony
    } else {
        if looks_like_headphones(name, icon) {
            BluetoothDeviceKind::Headphones
        } else {
            BluetoothDeviceKind::Other
        }
    }
}

fn is_supported_headphone(device: &BluetoothDevice) -> bool {
    match device.kind {
        BluetoothDeviceKind::AirPods | BluetoothDeviceKind::Sony => true,
        BluetoothDeviceKind::Headphones => true,
        BluetoothDeviceKind::Other => false,
    }
}

fn is_airpods(name: &str, uuids: &[String], manufacturer_data: &[(u16, Vec<u8>)]) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("airpods")
        || lower.contains("air pods")
        || uuids
            .iter()
            .any(|uuid| uuid.eq_ignore_ascii_case(AACP_UUID))
        || manufacturer_data
            .iter()
            .any(|(company, data)| *company == 0x004c && is_airpods_manufacturer_data(data))
}

fn is_airpods_manufacturer_data(data: &[u8]) -> bool {
    data.len() >= 2 && data[0] == 0x07 && data[1] == 0x19
}

fn is_sony(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("sony") || lower.starts_with("wh-") || lower.starts_with("wf-")
}

fn looks_like_headphones(name: &str, icon: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let icon = icon.to_ascii_lowercase();
    lower.contains("headphone")
        || lower.contains("headset")
        || lower.contains("earphone")
        || lower.contains("earbud")
        || lower.contains("buds")
        || lower.contains("beats")
        || lower.contains("pods")
        || icon.contains("headphone")
        || icon.contains("headset")
}

fn dedupe_devices(devices: &mut Vec<BluetoothDevice>) {
    let mut deduped: Vec<BluetoothDevice> = Vec::new();
    for device in devices.drain(..) {
        if let Some(existing) = deduped
            .iter_mut()
            .find(|existing| existing.mac == device.mac)
        {
            if !existing.connected && device.connected {
                *existing = device;
            }
        } else {
            deduped.push(device);
        }
    }
    *devices = deduped;
}

fn device_sort_key(device: &BluetoothDevice) -> (u8, String) {
    let rank = match device.kind {
        BluetoothDeviceKind::AirPods => 0,
        BluetoothDeviceKind::Sony => 1,
        BluetoothDeviceKind::Headphones => 2,
        BluetoothDeviceKind::Other => 3,
    };
    (rank, device.name.to_ascii_lowercase())
}

fn mac_from_bluez_path(path: &str) -> Option<String> {
    let suffix = path.rsplit('/').next()?.strip_prefix("dev_")?;
    let mac = suffix.replace('_', ":");
    if mac.split(':').count() == 6 {
        Some(mac)
    } else {
        None
    }
}

impl BluezObject {
    fn interface(&self, name: &str) -> Option<&BluezInterface> {
        self.interfaces
            .iter()
            .find(|interface| interface.name == name)
    }
}

impl BluezInterface {
    fn property(&self, name: &str) -> Option<&DbusValue> {
        self.properties
            .iter()
            .find(|property| property.name == name)
            .map(|property| &property.value)
    }

    fn string(&self, name: &str) -> Option<String> {
        match self.property(name)? {
            DbusValue::String(value) => Some(value.clone()),
            _ => None,
        }
    }

    fn bool(&self, name: &str) -> Option<bool> {
        match self.property(name)? {
            DbusValue::Bool(value) => Some(*value),
            _ => None,
        }
    }

    fn string_array(&self, name: &str) -> Option<Vec<String>> {
        match self.property(name)? {
            DbusValue::StringArray(value) => Some(value.clone()),
            _ => None,
        }
    }

    fn manufacturer_data(&self, name: &str) -> Option<Vec<(u16, Vec<u8>)>> {
        match self.property(name)? {
            DbusValue::ManufacturerData(value) => Some(value.clone()),
            _ => None,
        }
    }
}

struct DbusClient {
    stream: UnixStream,
    next_serial: u32,
}

impl DbusClient {
    fn connect_system() -> Result<Self, String> {
        let mut stream = UnixStream::connect(SYSTEM_BUS_SOCKET)
            .map_err(|error| format!("connect system bus failed: {error}"))?;
        authenticate_external(&mut stream)?;
        let mut client = Self {
            stream,
            next_serial: 1,
        };
        client.hello()?;
        Ok(client)
    }

    fn hello(&mut self) -> Result<(), String> {
        self.call_no_body(DBUS_DESTINATION, DBUS_PATH, DBUS_INTERFACE, "Hello")
    }

    fn add_bluez_signal_matches(&mut self) -> Result<(), String> {
        self.add_match(
            "type='signal',sender='org.bluez',interface='org.freedesktop.DBus.ObjectManager',member='InterfacesAdded'",
        )?;
        self.add_match(
            "type='signal',sender='org.bluez',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',path_namespace='/org/bluez'",
        )
    }

    fn add_match(&mut self, rule: &str) -> Result<(), String> {
        self.call_method_with_body(
            DBUS_DESTINATION,
            DBUS_PATH,
            DBUS_INTERFACE,
            "AddMatch",
            "s",
            build_string_body(rule),
        )
        .map(|_| ())
    }

    fn get_managed_objects(&mut self) -> Result<Vec<BluezObject>, String> {
        let message = self.call_method(
            BLUEZ_DESTINATION,
            BLUEZ_ROOT,
            OBJECT_MANAGER_INTERFACE,
            "GetManagedObjects",
        )?;
        parse_managed_objects(&message.body, message.little_endian)
    }

    fn collect_bluez_signal_objects(&mut self, timeout: Duration) -> Vec<BluezObject> {
        let deadline = Instant::now() + timeout;
        let mut objects = Vec::new();
        let _ = self
            .stream
            .set_read_timeout(Some(Duration::from_millis(250)));

        while Instant::now() < deadline {
            match read_dbus_message(&mut self.stream) {
                Ok(message) => {
                    if message.message_type != MSG_SIGNAL {
                        continue;
                    }
                    if message.interface.as_deref() == Some("org.freedesktop.DBus.ObjectManager")
                        && message.member.as_deref() == Some("InterfacesAdded")
                    {
                        match parse_interfaces_added(&message.body, message.little_endian) {
                            Ok(object) => objects.push(object),
                            Err(error) => eprintln!("BlueZ InterfacesAdded parse failed: {error}"),
                        }
                    } else if message.interface.as_deref()
                        == Some("org.freedesktop.DBus.Properties")
                        && message.member.as_deref() == Some("PropertiesChanged")
                    {
                        match parse_properties_changed(
                            message.path.as_deref(),
                            &message.body,
                            message.little_endian,
                        ) {
                            Ok(Some(object)) => objects.push(object),
                            Ok(None) => {}
                            Err(error) => {
                                eprintln!("BlueZ PropertiesChanged parse failed: {error}")
                            }
                        }
                    }
                }
                Err(error) if is_dbus_read_timeout(&error) => {}
                Err(error) => {
                    eprintln!("BlueZ signal read failed: {error}");
                    break;
                }
            }
        }

        let _ = self.stream.set_read_timeout(None);
        objects
    }

    fn set_discovery_filter(&mut self, path: &str) -> Result<(), String> {
        self.call_method_with_body(
            BLUEZ_DESTINATION,
            path,
            ADAPTER_INTERFACE,
            "SetDiscoveryFilter",
            "a{sv}",
            build_discovery_filter_body(),
        )
        .map(|_| ())
    }

    fn call_no_body(
        &mut self,
        destination: &str,
        path: &str,
        interface: &str,
        member: &str,
    ) -> Result<(), String> {
        self.call_method(destination, path, interface, member)
            .map(|_| ())
    }

    fn call_method(
        &mut self,
        destination: &str,
        path: &str,
        interface: &str,
        member: &str,
    ) -> Result<DbusMessage, String> {
        self.call_method_with_body(destination, path, interface, member, "", Vec::new())
    }

    fn call_method_with_body(
        &mut self,
        destination: &str,
        path: &str,
        interface: &str,
        member: &str,
        body_signature: &str,
        body: Vec<u8>,
    ) -> Result<DbusMessage, String> {
        let serial = self.next_serial;
        self.next_serial = self.next_serial.wrapping_add(1).max(1);
        let message = build_method_call(
            serial,
            destination,
            path,
            interface,
            member,
            body_signature,
            &body,
        );
        self.stream
            .write_all(&message)
            .map_err(|error| format!("write D-Bus method call failed: {error}"))?;

        loop {
            let reply = read_dbus_message(&mut self.stream)?;
            if reply.reply_serial != Some(serial) {
                continue;
            }

            return match reply.message_type {
                MSG_METHOD_RETURN => Ok(reply),
                MSG_ERROR => Err(reply
                    .error_name
                    .unwrap_or_else(|| "D-Bus method returned error".to_string())),
                other => Err(format!("unexpected D-Bus reply type {other}")),
            };
        }
    }
}

fn authenticate_external(stream: &mut UnixStream) -> Result<(), String> {
    let uid = unsafe { getuid() };
    let uid_hex = uid
        .to_string()
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<String>();
    stream
        .write_all(format!("\0AUTH EXTERNAL {uid_hex}\r\n").as_bytes())
        .map_err(|error| format!("write D-Bus auth failed: {error}"))?;
    let line = read_auth_line(stream)?;
    if !line.starts_with("OK ") {
        return Err(format!("D-Bus auth rejected: {}", line.trim()));
    }
    stream
        .write_all(b"BEGIN\r\n")
        .map_err(|error| format!("write D-Bus begin failed: {error}"))?;
    Ok(())
}

fn read_auth_line(stream: &mut UnixStream) -> Result<String, String> {
    let mut bytes = Vec::new();
    loop {
        let mut byte = [0u8; 1];
        stream
            .read_exact(&mut byte)
            .map_err(|error| format!("read D-Bus auth failed: {error}"))?;
        bytes.push(byte[0]);
        if byte[0] == b'\n' {
            return String::from_utf8(bytes).map_err(|error| error.to_string());
        }
    }
}

fn build_method_call(
    serial: u32,
    destination: &str,
    path: &str,
    interface: &str,
    member: &str,
    body_signature: &str,
    body: &[u8],
) -> Vec<u8> {
    let mut fields = DbusWriter::new();
    fields.write_header_string(FIELD_PATH, "o", path);
    fields.write_header_string(FIELD_INTERFACE, "s", interface);
    fields.write_header_string(FIELD_MEMBER, "s", member);
    fields.write_header_string(FIELD_DESTINATION, "s", destination);
    if !body_signature.is_empty() {
        fields.write_header_signature(body_signature);
    }

    let mut message = Vec::with_capacity(16 + fields.bytes.len() + body.len() + 8);
    message.push(b'l');
    message.push(MSG_METHOD_CALL);
    message.push(0);
    message.push(1);
    message.extend_from_slice(&(body.len() as u32).to_le_bytes());
    message.extend_from_slice(&serial.to_le_bytes());
    message.extend_from_slice(&(fields.bytes.len() as u32).to_le_bytes());
    message.extend_from_slice(&fields.bytes);
    while message.len() % 8 != 0 {
        message.push(0);
    }
    message.extend_from_slice(body);
    message
}

fn build_discovery_filter_body() -> Vec<u8> {
    let mut entries = DbusWriter::new();
    entries.write_sv_entry_string("Transport", "le");
    entries.write_sv_entry_bool("DuplicateData", true);

    let mut body = DbusWriter::new();
    body.write_u32(entries.bytes.len() as u32);
    body.align(8);
    body.bytes.extend_from_slice(&entries.bytes);
    body.bytes
}

fn build_string_body(value: &str) -> Vec<u8> {
    let mut body = DbusWriter::new();
    body.write_string(value);
    body.bytes
}

fn read_dbus_message(stream: &mut UnixStream) -> Result<DbusMessage, String> {
    let mut fixed = [0u8; 16];
    stream
        .read_exact(&mut fixed)
        .map_err(|error| format!("read D-Bus fixed header failed: {error}"))?;
    let little_endian = match fixed[0] {
        b'l' => true,
        b'B' => false,
        other => return Err(format!("unsupported D-Bus endian marker 0x{other:02X}")),
    };
    let message_type = fixed[1];
    let body_len = read_u32_from(&fixed[4..8], little_endian) as usize;
    let header_len = read_u32_from(&fixed[12..16], little_endian) as usize;
    let header_padded_len = align_usize(16 + header_len, 8);
    let rest_len = header_padded_len
        .checked_sub(16)
        .and_then(|header_rest| header_rest.checked_add(body_len))
        .ok_or_else(|| "D-Bus message length overflow".to_string())?;
    let mut rest = vec![0u8; rest_len];
    stream
        .read_exact(&mut rest)
        .map_err(|error| format!("read D-Bus message body failed: {error}"))?;

    let header_fields = rest
        .get(..header_len)
        .ok_or_else(|| "short D-Bus header fields".to_string())?;
    let header = parse_header_fields(header_fields, little_endian)?;
    let body_start = header_padded_len - 16;
    let body = rest
        .get(body_start..body_start + body_len)
        .ok_or_else(|| "short D-Bus body".to_string())?
        .to_vec();

    Ok(DbusMessage {
        message_type,
        reply_serial: header.reply_serial,
        error_name: header.error_name,
        path: header.path,
        interface: header.interface,
        member: header.member,
        body,
        little_endian,
    })
}

fn is_dbus_read_timeout(error: &str) -> bool {
    error.contains("Resource temporarily unavailable")
        || error.contains("timed out")
        || error.contains("would block")
        || error.contains("WouldBlock")
}

fn parse_header_fields(data: &[u8], little_endian: bool) -> Result<DbusHeaderFields, String> {
    let mut parser = DbusParser::new(data, little_endian);
    let mut fields = DbusHeaderFields::default();

    while parser.pos < data.len() {
        parser.align(8)?;
        if parser.pos >= data.len() {
            break;
        }
        let code = parser.read_u8()?;
        let value = parser.read_variant()?;
        match (code, value) {
            (FIELD_PATH, DbusValue::String(value)) => fields.path = Some(value),
            (FIELD_INTERFACE, DbusValue::String(value)) => fields.interface = Some(value),
            (FIELD_MEMBER, DbusValue::String(value)) => fields.member = Some(value),
            (FIELD_REPLY_SERIAL, DbusValue::U32(value)) => fields.reply_serial = Some(value),
            (FIELD_ERROR_NAME, DbusValue::String(value)) => fields.error_name = Some(value),
            _ => {}
        }
    }

    Ok(fields)
}

fn parse_managed_objects(body: &[u8], little_endian: bool) -> Result<Vec<BluezObject>, String> {
    let mut parser = DbusParser::new(body, little_endian);
    let objects_end = parser.read_array_start(8)?;
    let mut objects = Vec::new();

    while parser.pos < objects_end {
        parser.align(8)?;
        let path = parser.read_object_path()?;
        let interfaces_end = parser.read_array_start(8)?;
        let mut interfaces = Vec::new();

        while parser.pos < interfaces_end {
            parser.align(8)?;
            let name = parser.read_string()?;
            let properties_end = parser.read_array_start(8)?;
            let mut properties = Vec::new();

            while parser.pos < properties_end {
                parser.align(8)?;
                let name = parser.read_string()?;
                let value = parser.read_variant()?;
                properties.push(BluezProperty { name, value });
            }

            parser.pos = properties_end;
            interfaces.push(BluezInterface { name, properties });
        }

        parser.pos = interfaces_end;
        objects.push(BluezObject { path, interfaces });
    }

    Ok(objects)
}

fn parse_interfaces_added(body: &[u8], little_endian: bool) -> Result<BluezObject, String> {
    let mut parser = DbusParser::new(body, little_endian);
    let path = parser.read_object_path()?;
    let interfaces_end = parser.read_array_start(8)?;
    let mut interfaces = Vec::new();

    while parser.pos < interfaces_end {
        parser.align(8)?;
        let name = parser.read_string()?;
        let properties_end = parser.read_array_start(8)?;
        let mut properties = Vec::new();

        while parser.pos < properties_end {
            parser.align(8)?;
            let name = parser.read_string()?;
            let value = parser.read_variant()?;
            properties.push(BluezProperty { name, value });
        }

        parser.pos = properties_end;
        interfaces.push(BluezInterface { name, properties });
    }

    Ok(BluezObject { path, interfaces })
}

fn parse_properties_changed(
    path: Option<&str>,
    body: &[u8],
    little_endian: bool,
) -> Result<Option<BluezObject>, String> {
    let Some(path) = path else {
        return Ok(None);
    };

    let mut parser = DbusParser::new(body, little_endian);
    let interface_name = parser.read_string()?;
    if interface_name != DEVICE_INTERFACE {
        return Ok(None);
    }

    let properties_end = parser.read_array_start(8)?;
    let mut properties = Vec::new();
    while parser.pos < properties_end {
        parser.align(8)?;
        let name = parser.read_string()?;
        let value = parser.read_variant()?;
        properties.push(BluezProperty { name, value });
    }

    Ok(Some(BluezObject {
        path: path.to_string(),
        interfaces: vec![BluezInterface {
            name: interface_name,
            properties,
        }],
    }))
}

struct DbusWriter {
    bytes: Vec<u8>,
}

impl DbusWriter {
    fn new() -> Self {
        Self { bytes: Vec::new() }
    }

    fn align(&mut self, alignment: usize) {
        while self.bytes.len() % alignment != 0 {
            self.bytes.push(0);
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.bytes.push(value);
    }

    fn write_u32(&mut self, value: u32) {
        self.align(4);
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn write_bool(&mut self, value: bool) {
        self.write_u32(u32::from(value));
    }

    fn write_signature(&mut self, signature: &str) {
        self.write_u8(signature.len() as u8);
        self.bytes.extend_from_slice(signature.as_bytes());
        self.write_u8(0);
    }

    fn write_string(&mut self, value: &str) {
        self.align(4);
        self.write_u32(value.len() as u32);
        self.bytes.extend_from_slice(value.as_bytes());
        self.write_u8(0);
    }

    fn write_header_string(&mut self, field: u8, signature: &str, value: &str) {
        self.align(8);
        self.write_u8(field);
        self.write_signature(signature);
        self.align(type_alignment(signature));
        self.write_string(value);
    }

    fn write_header_signature(&mut self, value: &str) {
        self.align(8);
        self.write_u8(FIELD_SIGNATURE);
        self.write_signature("g");
        self.write_signature(value);
    }

    fn write_sv_entry_string(&mut self, key: &str, value: &str) {
        self.align(8);
        self.write_string(key);
        self.write_signature("s");
        self.write_string(value);
    }

    fn write_sv_entry_bool(&mut self, key: &str, value: bool) {
        self.align(8);
        self.write_string(key);
        self.write_signature("b");
        self.align(4);
        self.write_bool(value);
    }
}

struct DbusParser<'a> {
    data: &'a [u8],
    pos: usize,
    little_endian: bool,
}

impl<'a> DbusParser<'a> {
    fn new(data: &'a [u8], little_endian: bool) -> Self {
        Self {
            data,
            pos: 0,
            little_endian,
        }
    }

    fn align(&mut self, alignment: usize) -> Result<(), String> {
        self.pos = align_usize(self.pos, alignment);
        if self.pos > self.data.len() {
            return Err("D-Bus alignment moved past end of data".to_string());
        }
        Ok(())
    }

    fn read_u8(&mut self) -> Result<u8, String> {
        self.read_exact(1).map(|bytes| bytes[0])
    }

    fn read_u16(&mut self) -> Result<u16, String> {
        self.align(2)?;
        let little_endian = self.little_endian;
        self.read_exact(2)
            .map(|bytes| read_u16_from(bytes, little_endian))
    }

    fn read_i16(&mut self) -> Result<i16, String> {
        self.read_u16().map(|value| value as i16)
    }

    fn read_u32(&mut self) -> Result<u32, String> {
        self.align(4)?;
        let little_endian = self.little_endian;
        self.read_exact(4)
            .map(|bytes| read_u32_from(bytes, little_endian))
    }

    fn read_bool(&mut self) -> Result<bool, String> {
        self.read_u32().map(|value| value != 0)
    }

    fn read_string(&mut self) -> Result<String, String> {
        self.align(4)?;
        let len = self.read_u32()? as usize;
        let bytes = self.read_exact(len)?;
        let nul = self.read_u8()?;
        if nul != 0 {
            return Err("D-Bus string missing NUL terminator".to_string());
        }
        String::from_utf8(bytes.to_vec()).map_err(|error| error.to_string())
    }

    fn read_object_path(&mut self) -> Result<String, String> {
        self.read_string()
    }

    fn read_signature(&mut self) -> Result<String, String> {
        let len = self.read_u8()? as usize;
        let bytes = self.read_exact(len)?;
        let nul = self.read_u8()?;
        if nul != 0 {
            return Err("D-Bus signature missing NUL terminator".to_string());
        }
        String::from_utf8(bytes.to_vec()).map_err(|error| error.to_string())
    }

    fn read_array_start(&mut self, element_alignment: usize) -> Result<usize, String> {
        self.align(4)?;
        let len = self.read_u32()? as usize;
        self.align(element_alignment)?;
        self.pos
            .checked_add(len)
            .filter(|end| *end <= self.data.len())
            .ok_or_else(|| "D-Bus array length exceeds message body".to_string())
    }

    fn read_variant(&mut self) -> Result<DbusValue, String> {
        let signature = self.read_signature()?;
        match signature.as_str() {
            "s" | "o" => self.read_string().map(DbusValue::String),
            "b" => self.read_bool().map(DbusValue::Bool),
            "u" => self.read_u32().map(DbusValue::U32),
            "n" => self.read_i16().map(|_| DbusValue::Other),
            "as" => self.read_string_array().map(DbusValue::StringArray),
            "ay" => self.read_byte_array().map(DbusValue::Bytes),
            "a{qv}" => self
                .read_manufacturer_data()
                .map(DbusValue::ManufacturerData),
            _ => {
                self.skip_value(&signature)?;
                Ok(DbusValue::Other)
            }
        }
    }

    fn read_string_array(&mut self) -> Result<Vec<String>, String> {
        let end = self.read_array_start(4)?;
        let mut values = Vec::new();
        while self.pos < end {
            values.push(self.read_string()?);
        }
        self.pos = end;
        Ok(values)
    }

    fn read_byte_array(&mut self) -> Result<Vec<u8>, String> {
        let end = self.read_array_start(1)?;
        let bytes = self.read_exact(end - self.pos)?.to_vec();
        self.pos = end;
        Ok(bytes)
    }

    fn read_manufacturer_data(&mut self) -> Result<Vec<(u16, Vec<u8>)>, String> {
        let end = self.read_array_start(8)?;
        let mut values = Vec::new();

        while self.pos < end {
            self.align(8)?;
            let company = self.read_u16()?;
            if let DbusValue::Bytes(bytes) = self.read_variant()? {
                values.push((company, bytes));
            }
        }

        self.pos = end;
        Ok(values)
    }

    fn skip_value(&mut self, signature: &str) -> Result<(), String> {
        let end = split_one_signature(signature, 0)?;
        self.skip_one(&signature[..end])
    }

    fn skip_one(&mut self, signature: &str) -> Result<(), String> {
        match signature.as_bytes().first().copied() {
            Some(b'y') => {
                self.read_u8()?;
            }
            Some(b'b') | Some(b'i') | Some(b'u') | Some(b'h') => {
                self.read_u32()?;
            }
            Some(b'n') | Some(b'q') => {
                self.read_u16()?;
            }
            Some(b'x') | Some(b't') | Some(b'd') => {
                self.align(8)?;
                self.read_exact(8)?;
            }
            Some(b's') | Some(b'o') => {
                self.read_string()?;
            }
            Some(b'g') => {
                self.read_signature()?;
            }
            Some(b'v') => {
                self.read_variant()?;
            }
            Some(b'a') => {
                let element = &signature[1..split_one_signature(signature, 1)?];
                let end = self.read_array_start(type_alignment(element))?;
                while self.pos < end {
                    self.skip_one(element)?;
                }
                self.pos = end;
            }
            Some(b'(') => {
                self.align(8)?;
                let inner = &signature[1..signature.len() - 1];
                self.skip_compound(inner)?;
            }
            Some(b'{') => {
                self.align(8)?;
                let inner = &signature[1..signature.len() - 1];
                self.skip_compound(inner)?;
            }
            Some(other) => return Err(format!("unsupported D-Bus signature byte {other}")),
            None => return Err("empty D-Bus signature".to_string()),
        }
        Ok(())
    }

    fn skip_compound(&mut self, signature: &str) -> Result<(), String> {
        let mut offset = 0;
        while offset < signature.len() {
            let end = split_one_signature(signature, offset)?;
            self.skip_one(&signature[offset..end])?;
            offset = end;
        }
        Ok(())
    }

    fn read_exact(&mut self, len: usize) -> Result<&'a [u8], String> {
        let end = self
            .pos
            .checked_add(len)
            .filter(|end| *end <= self.data.len())
            .ok_or_else(|| "short D-Bus message".to_string())?;
        let bytes = &self.data[self.pos..end];
        self.pos = end;
        Ok(bytes)
    }
}

fn split_one_signature(signature: &str, start: usize) -> Result<usize, String> {
    let bytes = signature.as_bytes();
    let Some(kind) = bytes.get(start).copied() else {
        return Err("empty D-Bus signature segment".to_string());
    };

    match kind {
        b'y' | b'b' | b'n' | b'q' | b'i' | b'u' | b'x' | b't' | b'd' | b's' | b'o' | b'g'
        | b'h' | b'v' => Ok(start + 1),
        b'a' => split_one_signature(signature, start + 1),
        b'(' => split_container_signature(signature, start, b'(', b')'),
        b'{' => split_container_signature(signature, start, b'{', b'}'),
        other => Err(format!("unsupported D-Bus signature byte {other}")),
    }
}

fn split_container_signature(
    signature: &str,
    start: usize,
    open: u8,
    close: u8,
) -> Result<usize, String> {
    let mut depth = 0usize;
    for (index, byte) in signature.as_bytes().iter().copied().enumerate().skip(start) {
        if byte == open {
            depth += 1;
        } else if byte == close {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Ok(index + 1);
            }
        }
    }
    Err(format!(
        "unterminated D-Bus container signature {}",
        signature
    ))
}

fn type_alignment(signature: &str) -> usize {
    match signature.as_bytes().first().copied() {
        Some(b'y') | Some(b'g') | Some(b'v') => 1,
        Some(b'n') | Some(b'q') => 2,
        Some(b'b') | Some(b'i') | Some(b'u') | Some(b's') | Some(b'o') | Some(b'a')
        | Some(b'h') => 4,
        Some(b'x') | Some(b't') | Some(b'd') | Some(b'(') | Some(b'{') => 8,
        _ => 1,
    }
}

fn read_u16_from(bytes: &[u8], little_endian: bool) -> u16 {
    let bytes = [bytes[0], bytes[1]];
    if little_endian {
        u16::from_le_bytes(bytes)
    } else {
        u16::from_be_bytes(bytes)
    }
}

fn read_u32_from(bytes: &[u8], little_endian: bool) -> u32 {
    let bytes = [bytes[0], bytes[1], bytes[2], bytes[3]];
    if little_endian {
        u32::from_le_bytes(bytes)
    } else {
        u32::from_be_bytes(bytes)
    }
}

fn align_usize(value: usize, alignment: usize) -> usize {
    (value + alignment - 1) & !(alignment - 1)
}

unsafe extern "C" {
    fn getuid() -> u32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mac_from_bluez_path() {
        assert_eq!(
            mac_from_bluez_path("/org/bluez/hci0/dev_50_F3_51_E8_94_5E"),
            Some("50:F3:51:E8:94:5E".to_string())
        );
    }

    #[test]
    fn identifies_airpods_from_name() {
        assert!(is_airpods("Owl AirPods Pro", &[], &[]));
    }

    #[test]
    fn identifies_airpods_from_aacp_uuid() {
        assert!(is_airpods("Owl Headphones", &[AACP_UUID.to_string()], &[]));
    }

    #[test]
    fn identifies_airpods_from_apple_manufacturer_data() {
        assert!(is_airpods("Unknown", &[], &[(0x004c, vec![0x07, 0x19])]));
    }

    #[test]
    fn recognizes_headphone_names() {
        assert!(looks_like_headphones("Quiet Headphones", ""));
        assert!(looks_like_headphones("Galaxy Buds", ""));
        assert!(!looks_like_headphones("WILLEN", "audio-speakers"));
    }
}
