# LHeadphone

Rust backend plus QML page for AirPods control experiments on Linux and Plasma 6.

The current runnable slice focuses on AirPods. It opens a native Linux Bluetooth L2CAP socket directly from Rust, connects to the AirPods AACP PSM `0x1001`, sends the AirPods bootstrap packets, and then writes AirPods control packets from the QML page. It does not shell out to `bluetoothctl`.

## Run

```sh
./scripts/run-dev.sh
```

Or run the pieces separately:

```sh
cargo build --bin lheadphoned
sudo setcap cap_net_admin,cap_net_raw+ep target/debug/lheadphoned
target/debug/lheadphoned --port 8765
qmlscene6 qml/Main.qml
```

Backend API:

```text
GET  /health
GET  /api/state
GET  /api/devices
POST /api/scan
POST /api/connect
POST /api/disconnect
GET  /api/logs
POST /api/debug/log-test
POST /api/debug/aacp-inject
POST /api/airpods/noise-mode
POST /api/airpods/conversation-awareness
POST /api/airpods/ear-detection
POST /api/airpods/rename
POST /api/sony/ambient
POST /api/sony/vpt
POST /api/sony/sound-position
POST /api/sony/disable-effects
```

## Current Transport Boundary

`src/protocol/airpods.rs` handles AACP packet construction, AACP notification parsing, AirPods BLE proximity advertisement parsing, IRK/RPA verification, and ENC_KEY decryption of the encrypted BLE battery block.

`src/bluetooth/linux.rs` owns the native Linux `AF_BLUETOOTH` / `BTPROTO_L2CAP` socket code used by the AirPods backend.

`src/bluetooth/hci.rs` owns the raw Linux HCI LE scan path. It opens an HCI raw socket, enables passive LE scanning, continuously reads advertising reports, and extracts Apple manufacturer payloads with the AirPods `07 19` proximity prefix.

`src/bluetooth/bluez.rs` owns the native BlueZ D-Bus connectable device discovery path. The backend starts a background raw HCI BLE scanner at launch, so AirPods BLE status updates arrive without pressing Scan. The Scan button calls `/api/scan` only to run a short BlueZ discovery for paired/connectable devices and merge those devices with the latest background BLE state. It does not shell out to `bluetoothctl`.

Raw HCI scan needs the process to be allowed to send HCI commands, usually through root or capabilities such as `CAP_NET_ADMIN`/`CAP_NET_RAW`. `scripts/run-dev.sh` builds the backend, grants those capabilities to `target/debug/lheadphoned` when needed, and starts that binary directly. If capabilities are not available, the background BLE scanner logs the raw HCI error and retries; `/api/scan` can still use BlueZ D-Bus discovery for connectable devices.

`src/main.rs` owns state, the local API, AirPods bootstrap, and command dispatch. You can still enter an AirPods MAC address manually, but the normal path is to scan and choose a detected AirPods device from the QML list.

Sony is a dummy target for now. The old Sony protocol module is kept for later, but runtime work is focused on AirPods.

The Log tab has debug buttons that call `/api/debug/log-test` and `/api/debug/aacp-inject`. They are only for verifying the backend-to-QML log and AACP parser path without connecting real AirPods.

The API shape intentionally mirrors the D-Bus methods from the protocol notes, so the QML frontend can later move from local HTTP polling to a D-Bus service without changing the user-facing controls.

## Verify

```sh
cargo test
qmllint qml/Main.qml
```
