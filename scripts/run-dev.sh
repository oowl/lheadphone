#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

PORT="${LHEADPHONE_PORT:-8765}"
BACKEND_BIN="${LHEADPHONE_BACKEND_BIN:-target/debug/lheadphoned}"
BACKEND_CAPS="cap_net_admin,cap_net_raw+ep"

cargo build --bin lheadphoned

backend_has_caps() {
  if ! command -v getcap >/dev/null 2>&1; then
    return 1
  fi

  local caps
  caps="$(getcap "$BACKEND_BIN" 2>/dev/null || true)"
  [[ "$caps" == *cap_net_admin* && "$caps" == *cap_net_raw* ]]
}

ensure_backend_caps() {
  if backend_has_caps; then
    return
  fi

  if ! command -v setcap >/dev/null 2>&1; then
    echo "warning: setcap not found; raw HCI BLE scan may fail" >&2
    return
  fi

  echo "Granting $BACKEND_CAPS to $BACKEND_BIN"
  if setcap "$BACKEND_CAPS" "$BACKEND_BIN" 2>/dev/null; then
    return
  fi

  if command -v sudo >/dev/null 2>&1; then
    sudo setcap "$BACKEND_CAPS" "$BACKEND_BIN"
    return
  fi

  echo "warning: could not set capabilities on $BACKEND_BIN; raw HCI BLE scan may fail" >&2
}

ensure_backend_caps

"$BACKEND_BIN" --port "$PORT" &
BACKEND_PID="$!"

cleanup() {
  kill "$BACKEND_PID" >/dev/null 2>&1 || true
}
trap cleanup EXIT

sleep 0.4
QT_QUICK_CONTROLS_STYLE="${QT_QUICK_CONTROLS_STYLE:-org.kde.desktop}" \
  qml6 --apptype widget --qwindowicon lheadphone qml/Main.qml
