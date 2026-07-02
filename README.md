# LHeadphone

Rust backend plus QML page for AirPods control experiments on Linux and Plasma 6.

The current runnable slice focuses on AirPods. It opens a native Linux Bluetooth L2CAP socket directly from Rust, connects to the AirPods AACP PSM `0x1001`, sends the AirPods bootstrap packets, and then writes AirPods control packets from the QML page. It does not shell out to `bluetoothctl`.

## Screenshots
<img width="658" height="788" alt="image" src="https://github.com/user-attachments/assets/76e8414f-a8be-41c8-90c0-2af23c7f9496" />
<img width="2080" height="1714" alt="image" src="https://github.com/user-attachments/assets/8ede718b-c88d-459a-b5de-ab5c8371854b" />


## Run

```sh
./scripts/run-dev.sh
```

Or run the pieces separately:

```sh
cargo build --bin lheadphoned
sudo setcap cap_net_admin,cap_net_raw+ep target/debug/lheadphoned
target/debug/lheadphoned --port 8765
QT_QUICK_CONTROLS_STYLE=org.kde.desktop qml6 --apptype widget --qwindowicon lheadphone qml/Main.qml
```

The QML UI creates a system tray icon at startup. Left-click the tray icon to show or hide the main window; right-click it for a small native menu. AirPods controls stay in the main window or the Plasma applet frontend.

## Plasma Applet

The Plasma applet in `plasmoid/` is a separate frontend for the same local backend. It does not depend on the QML debug window being open.
The applet's `Open App` button launches the installed desktop application through the `lheadphone:open` URL handler. The package should install `packaging/lheadphone.desktop` and provide an `lheadphone` launcher or binary that opens the QML app. The installed launcher keeps one QML UI instance per user session, so later launches activate the existing window instead of starting another copy.

For local widget testing:

```sh
./scripts/run-plasmoid-dev.sh
```

To install the applet for the current user:

```sh
kpackagetool6 --type Plasma/Applet --install plasmoid
```

After installing, add `LHeadphone` from Plasma's widget picker. If you change the applet files later, use `--upgrade plasmoid`.

## Arch Package

Build a local Arch Linux package from this checkout:

```sh
./scripts/build-arch-package.sh
```

The package installs:

```text
/usr/bin/lheadphone
/usr/bin/lheadphone-ui
/usr/bin/lheadphoned
/usr/share/lheadphone/qml
/usr/share/plasma/plasmoids/org.kde.plasma.lheadphone
/usr/share/applications/lheadphone.desktop
/usr/share/icons/hicolor/scalable/apps/lheadphone.svg
/usr/lib/systemd/user/lheadphoned.service
```

After installing the package, enable the backend if you want the widget to work without opening the app first:

```sh
systemctl --user enable --now lheadphoned.service
```

If the app does not appear in the KDE launcher immediately after installation, refresh the KDE service cache:

```sh
kbuildsycoca6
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
cargo fmt --all -- --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cmake -S . -B build/ci -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
cmake --build build/ci
desktop-file-validate packaging/lheadphone.desktop
xmllint --noout packaging/lheadphone.svg
/usr/lib/qt6/bin/qmllint --unqualified disable qml/Main.qml
/usr/lib/qt6/bin/qmllint --unqualified disable plasmoid/contents/ui/*.qml
APPSTREAM_XML="$(mktemp)"
KPACKAGE_ROOT="$(mktemp -d)"
kpackagetool6 --type Plasma/Applet --appstream-metainfo-output "$APPSTREAM_XML" --appstream-metainfo plasmoid
appstreamcli validate --no-net --explain "$APPSTREAM_XML"
kpackagetool6 --type Plasma/Applet --packageroot "$KPACKAGE_ROOT" --install plasmoid
```
