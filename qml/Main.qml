import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Qt.labs.platform as Platform

ApplicationWindow {
    id: root

    width: 1160
    height: 880
    minimumWidth: 940
    minimumHeight: 640
    visible: true
    title: "LHeadphone"
    color: theme.bg

    // ----- Backend state -----
    property string backendUrl: "http://127.0.0.1:8765"
    property bool backendOnline: false
    property bool scanning: false
    property string errorText: ""
    property string transport: "airpods-l2cap"
    property string airpodsMacInput: ""
    property int currentTab: 0
    property var selected: ({ "mac": null, "name": null, "kind": "unknown" })
    property var selectedDevice: ({ "mac": "", "name": "", "kind": "unknown", "connected": false, "demo": false })
    property var airpods: ({
        "noiseMode": "off",
        "conversationAwareness": false,
        "conversationLevel": null,
        "conversationState": "unknown",
        "earDetection": true,
        "primarySide": "unknown",
        "leftEar": "unknown",
        "rightEar": "unknown",
        "primaryEar": "unknown",
        "secondaryEar": "unknown",
        "ble": null,
        "bleKeys": [],
        "lastStemPress": null,
        "deviceInfo": [],
        "battery": ({ "left": null, "right": null, "case": null })
    })

    // ----- Design tokens -----
    QtObject {
        id: theme
        readonly property color bg: "#0e1013"
        readonly property color surface: "#171a20"
        readonly property color surface2: "#1e222b"
        readonly property color hover: "#242a35"
        readonly property color border: "#282e39"
        readonly property color borderStrong: "#3a4250"
        readonly property color text: "#eceef2"
        readonly property color textDim: "#8b93a1"
        readonly property color textFaint: "#5c6371"
        readonly property color accent: "#4f7cff"
        readonly property color accentSoft: "#1a2340"
        readonly property color green: "#3ddc84"
        readonly property color amber: "#f5b342"
        readonly property color red: "#ff6b6b"
        readonly property color track: "#2a303c"
    }

    ListModel { id: devicesModel }
    ListModel { id: logsModel }

    // ================= Networking =================
    function request(method, path, payload, callback) {
        var xhr = new XMLHttpRequest()
        xhr.onreadystatechange = function() {
            if (xhr.readyState !== 4) {
                return
            }
            if (xhr.status >= 200 && xhr.status < 300) {
                root.backendOnline = true
                root.errorText = ""
                var data = {}
                if (xhr.responseText.length > 0) {
                    data = JSON.parse(xhr.responseText)
                }
                if (callback) {
                    callback(data)
                }
            } else {
                root.scanning = false
                root.backendOnline = false
                root.errorText = xhr.status > 0 ? ("HTTP " + xhr.status) : "Backend offline"
            }
        }
        xhr.open(method, root.backendUrl + path)
        xhr.setRequestHeader("Content-Type", "application/json")
        xhr.send(payload === undefined || payload === null ? "" : JSON.stringify(payload))
    }

    function applyState(data) {
        var state = data.state ? data.state : data
        if (!state) {
            return
        }
        root.selected = state.selected || root.selected
        root.transport = state.transport || root.transport
        root.airpods = state.airpods || root.airpods

        devicesModel.clear()
        var devices = state.devices || []
        for (var i = 0; i < devices.length; i++) {
            devicesModel.append({
                "mac": devices[i].mac || "",
                "name": devices[i].name || "Unknown",
                "kind": devices[i].kind || "unknown",
                "connected": devices[i].connected === true,
                "demo": devices[i].demo === true
            })
        }

        logsModel.clear()
        var logs = state.logs || []
        for (var j = 0; j < logs.length; j++) {
            logsModel.append({ "message": logs[j] })
        }

        root.syncSelectedDevice()
    }

    function refreshState() { root.request("GET", "/api/state", null, root.applyState) }

    function scanDevices() {
        root.scanning = true
        root.request("POST", "/api/scan", {}, function(data) {
            root.scanning = false
            root.applyState(data)
        })
    }

    function connectAirPods(mac) {
        var normalized = root.normalizeMac(mac)
        if (!root.isMacAddress(normalized)) {
            root.errorText = "Enter a valid AirPods MAC address"
            return
        }
        root.airpodsMacInput = normalized
        root.request("POST", "/api/connect", { "mac": normalized, "kind": "airpods" }, root.applyState)
    }

    function connectDevice(mac, kind) {
        if (kind === "airpods") {
            root.connectAirPods(mac)
        } else {
            root.errorText = "Only AirPods controls are implemented"
        }
    }

    function disconnectDevice() { root.request("POST", "/api/disconnect", {}, root.applyState) }
    function setNoiseMode(mode) { root.request("POST", "/api/airpods/noise-mode", { "mode": mode }, root.applyState) }
    function setConversationAwareness(enabled) { root.request("POST", "/api/airpods/conversation-awareness", { "enabled": enabled }, root.applyState) }
    function setEarDetection(enabled) { root.request("POST", "/api/airpods/ear-detection", { "enabled": enabled }, root.applyState) }
    function debugLogTest() { root.request("POST", "/api/debug/log-test", { "message": "QML log button" }, root.applyState) }
    function debugAacpSample(kind) { root.request("POST", "/api/debug/aacp-inject", { "kind": kind }, root.applyState) }

    // ================= Helpers =================
    function normalizeMac(value) {
        var compact = (value || "").replace(/[^0-9a-fA-F]/g, "").toUpperCase()
        if (compact.length !== 12) {
            return (value || "").trim().toUpperCase()
        }
        var parts = []
        for (var i = 0; i < compact.length; i += 2) {
            parts.push(compact.slice(i, i + 2))
        }
        return parts.join(":")
    }

    function isMacAddress(value) {
        return /^([0-9A-F]{2}:){5}[0-9A-F]{2}$/.test((value || "").trim().toUpperCase())
    }

    function setSelectedDevice(mac, name, kind, connected, demo) {
        root.selectedDevice = {
            "mac": mac || "",
            "name": name || "Unknown",
            "kind": kind || "unknown",
            "connected": connected === true,
            "demo": demo === true
        }
        if (kind === "airpods" && mac && mac.length > 0) {
            root.airpodsMacInput = mac
        }
    }

    function syncSelectedDevice() {
        var targetMac = root.selected && root.selected.mac ? root.selected.mac : root.selectedDevice.mac
        if (targetMac) {
            for (var i = 0; i < devicesModel.count; i++) {
                var device = devicesModel.get(i)
                if (device.mac === targetMac) {
                    root.setSelectedDevice(device.mac, device.name, device.kind, device.connected, device.demo)
                    return
                }
            }
        }
        if (devicesModel.count > 0) {
            var first = devicesModel.get(0)
            root.setSelectedDevice(first.mac, first.name, first.kind, first.connected, first.demo)
        } else {
            root.selectedDevice = { "mac": "", "name": "", "kind": "unknown", "connected": false, "demo": false }
        }
    }

    function hasSelectedDevice() { return root.selectedDevice && root.selectedDevice.mac && root.selectedDevice.mac.length > 0 }
    function selectedIsAirPods() { return root.selectedDevice && root.selectedDevice.kind === "airpods" }
    function deviceSupportsControl(kind) { return kind === "airpods" }

    function batteryValue(part) {
        var battery = root.airpods.battery || {}
        var value = battery[part]
        return value === null || value === undefined ? null : value
    }

    function batteryStatus(part) {
        var battery = root.airpods.battery || {}
        return battery[part + "Status"] || "unknown"
    }

    function bleBatteryText(part) {
        var ble = root.airpods.ble || {}
        var value = ble[part + "Battery"]
        return value === null || value === undefined ? "--" : (value + "%")
    }

    function bleValue(key) {
        var ble = root.airpods.ble || {}
        var value = ble[key]
        return value === null || value === undefined || value === "" ? "--" : value.toString()
    }

    function airpodsValue(key) {
        var value = root.airpods[key]
        return value === null || value === undefined || value === "" ? "--" : value.toString()
    }

    function airpodsCount(key) {
        var value = root.airpods[key]
        return value && value.length !== undefined ? value.length.toString() : "0"
    }

    function kindLabel(kind) {
        if (kind === "airpods") return "AirPods"
        if (kind === "sony") return "Sony"
        if (kind === "headphones") return "Headphones"
        return "Unknown"
    }

    function pretty(value) {
        if (value === null || value === undefined || value === "" || value === "unknown") return "—"
        var s = value.toString().replace(/_/g, " ")
        return s.charAt(0).toUpperCase() + s.slice(1)
    }

    function noiseModeLabel(mode) {
        if (mode === "anc") return "Noise Cancellation"
        if (mode === "transparency") return "Transparency"
        if (mode === "adaptive") return "Adaptive"
        return "Off"
    }

    function batteryPercentText(part) {
        var value = root.batteryValue(part)
        return value === null || value === undefined ? "--" : (value + "%")
    }

    function trayIconSource() {
        return Qt.resolvedUrl(root.selectedIsAirPods()
            ? "assets/airpods-tray.svg"
            : "assets/headphones-tray.svg")
    }

    function trayTooltip() {
        if (!root.hasSelectedDevice()) {
            return root.backendOnline ? "LHeadphone" : "LHeadphone · Backend offline"
        }
        var text = root.selectedDevice.name
        if (root.selectedIsAirPods()) {
            text += " · L " + root.batteryPercentText("left")
                 + " · R " + root.batteryPercentText("right")
                 + " · Case " + root.batteryPercentText("case")
        }
        return text
    }

    function showMainWindow() {
        root.visible = true
        root.show()
        root.raise()
        root.requestActivate()
    }

    function toggleMainWindow() {
        if (root.visible && root.active) {
            root.visible = false
        } else {
            root.showMainWindow()
        }
    }

    Component.onCompleted: {
        // Center on the current screen so the window never opens partly
        // off the left/top edge on window managers that don't auto-place.
        var sw = Screen.desktopAvailableWidth
        var sh = Screen.desktopAvailableHeight
        if (sw > 0 && sh > 0) {
            root.x = Math.max(0, Math.round((sw - root.width) / 2))
            root.y = Math.max(0, Math.round((sh - root.height) / 2))
        }
        root.refreshState()
    }

    Timer {
        interval: 2500
        running: true
        repeat: true
        onTriggered: root.refreshState()
    }

    Platform.SystemTrayIcon {
        id: trayIcon
        visible: true
        icon.name: root.selectedIsAirPods() ? "audio-headphones-symbolic" : "audio-headphones"
        icon.source: root.trayIconSource()
        icon.mask: true
        tooltip: root.trayTooltip()

        Component.onCompleted: trayIcon.show()

        onActivated: function(reason) {
            if (reason === Platform.SystemTrayIcon.Trigger
                    || reason === Platform.SystemTrayIcon.DoubleClick) {
                root.toggleMainWindow()
            }
        }

        menu: Platform.Menu {
            Platform.MenuItem {
                text: root.visible ? "Hide LHeadphone" : "Show LHeadphone"
                onTriggered: root.visible ? root.visible = false : root.showMainWindow()
            }
            Platform.MenuItem {
                text: "Refresh State"
                onTriggered: root.refreshState()
            }
            Platform.MenuItem {
                text: root.scanning ? "Scanning..." : "Scan for Devices"
                enabled: !root.scanning
                onTriggered: root.scanDevices()
            }
            Platform.MenuItem {
                text: root.selectedDevice.connected ? "Disconnect" : "Connect"
                enabled: root.hasSelectedDevice()
                    && (root.selectedDevice.connected || root.deviceSupportsControl(root.selectedDevice.kind))
                onTriggered: root.selectedDevice.connected
                    ? root.disconnectDevice()
                    : root.connectDevice(root.selectedDevice.mac, root.selectedDevice.kind)
            }
            Platform.MenuItem {
                separator: true
            }
            Platform.MenuItem {
                text: "Quit"
                onTriggered: Qt.quit()
            }
        }
    }

    // ================= Layout =================
    RowLayout {
        anchors.fill: parent
        spacing: 0

        // ---------- Sidebar ----------
        Rectangle {
            Layout.preferredWidth: 320
            Layout.minimumWidth: 300
            Layout.fillHeight: true
            color: theme.surface

            Rectangle {
                width: 1
                height: parent.height
                anchors.right: parent.right
                color: theme.border
            }

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 20
                spacing: 16

                // Brand
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12

                    Rectangle {
                        Layout.preferredWidth: 40
                        Layout.preferredHeight: 40
                        radius: 11
                        gradient: Gradient {
                            GradientStop { position: 0; color: "#5b8bff" }
                            GradientStop { position: 1; color: "#3d5ce0" }
                        }
                        DeviceGlyph {
                            anchors.centerIn: parent
                            width: 22
                            height: 22
                            kind: "airpods"
                            stroke: "#ffffff"
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 0
                        Label {
                            text: "LHeadphone"
                            color: theme.text
                            font.pixelSize: 17
                            font.weight: Font.DemiBold
                        }
                        Label {
                            text: "AirPods control"
                            color: theme.textFaint
                            font.pixelSize: 11
                        }
                    }

                    StatusPill { online: root.backendOnline }
                }

                // Scan
                AccentButton {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 40
                    text: root.scanning ? "Scanning…" : "Scan for devices"
                    busy: root.scanning
                    enabled: !root.scanning
                    onClicked: root.scanDevices()
                }

                // Section header
                RowLayout {
                    Layout.fillWidth: true
                    Label {
                        text: "DEVICES"
                        color: theme.textFaint
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        font.letterSpacing: 1
                        Layout.fillWidth: true
                    }
                    Label {
                        text: devicesModel.count.toString()
                        color: theme.textFaint
                        font.pixelSize: 11
                    }
                }

                // Device list
                ScrollView {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

                    Column {
                        width: parent.width
                        spacing: 8

                        Rectangle {
                            visible: devicesModel.count === 0
                            width: parent.width
                            height: 110
                            radius: 12
                            color: "transparent"
                            border.color: theme.border
                            border.width: 1

                            Column {
                                anchors.centerIn: parent
                                spacing: 6
                                Label {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    text: root.scanning ? "Searching…" : "No devices found"
                                    color: theme.textDim
                                    font.pixelSize: 13
                                }
                                Label {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    text: "Scan or add a MAC below"
                                    color: theme.textFaint
                                    font.pixelSize: 11
                                }
                            }
                        }

                        Repeater {
                            model: devicesModel
                            DeviceRow {
                                required property string mac
                                required property string name
                                required property string kind
                                required property bool connected
                                required property bool demo
                                width: parent.width
                                macAddress: mac
                                deviceName: name
                                deviceKind: kind
                                isConnected: connected
                                isSelected: root.selectedDevice && root.selectedDevice.mac === mac
                            }
                        }
                    }
                }

                // Manual connect
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 44
                    radius: 10
                    color: theme.surface2
                    border.color: macField.activeFocus ? theme.accent : theme.border

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 6
                        spacing: 6

                        TextField {
                            id: macField
                            Layout.fillWidth: true
                            placeholderText: "Add AirPods MAC…"
                            placeholderTextColor: theme.textFaint
                            color: theme.text
                            text: root.airpodsMacInput
                            font.pixelSize: 13
                            inputMethodHints: Qt.ImhUppercaseOnly | Qt.ImhNoPredictiveText
                            onTextEdited: root.airpodsMacInput = text
                            onAccepted: root.connectAirPods(text)
                            background: Item {}
                        }

                        Rectangle {
                            Layout.preferredWidth: 32
                            Layout.preferredHeight: 32
                            radius: 8
                            color: addArea.containsMouse ? theme.accent : theme.hover
                            Label {
                                anchors.centerIn: parent
                                text: "→"
                                color: theme.text
                                font.pixelSize: 16
                            }
                            MouseArea {
                                id: addArea
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.connectAirPods(macField.text)
                            }
                        }
                    }
                }
            }
        }

        // ---------- Main ----------
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            // Empty state
            ColumnLayout {
                anchors.centerIn: parent
                spacing: 14
                visible: !root.hasSelectedDevice()

                DeviceGlyph {
                    Layout.alignment: Qt.AlignHCenter
                    Layout.preferredWidth: 64
                    Layout.preferredHeight: 64
                    kind: "airpods"
                    stroke: theme.borderStrong
                }
                Label {
                    Layout.alignment: Qt.AlignHCenter
                    text: "Select a device"
                    color: theme.text
                    font.pixelSize: 18
                    font.weight: Font.DemiBold
                }
                Label {
                    Layout.alignment: Qt.AlignHCenter
                    text: "Scan for your AirPods or pick one from the list on the left."
                    color: theme.textDim
                    font.pixelSize: 13
                }
            }

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 24
                spacing: 18
                visible: root.hasSelectedDevice()

                // Header
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 14

                    Rectangle {
                        Layout.preferredWidth: 52
                        Layout.preferredHeight: 52
                        radius: 14
                        color: theme.surface2
                        border.color: theme.border
                        DeviceGlyph {
                            anchors.centerIn: parent
                            width: 28
                            height: 28
                            kind: root.selectedDevice.kind
                            stroke: theme.text
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 3
                        Label {
                            text: root.selectedDevice.name
                            color: theme.text
                            font.pixelSize: 22
                            font.weight: Font.DemiBold
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                        }
                        RowLayout {
                            spacing: 8
                            StatusDot { active: root.selectedDevice.connected }
                            Label {
                                text: (root.selectedDevice.connected ? "Connected" : "Not connected")
                                      + "  ·  " + root.kindLabel(root.selectedDevice.kind)
                                      + "  ·  " + root.selectedDevice.mac
                                color: theme.textDim
                                font.pixelSize: 12
                            }
                        }
                    }

                    Label {
                        visible: root.errorText.length > 0
                        text: root.errorText
                        color: theme.red
                        font.pixelSize: 12
                        Layout.maximumWidth: 220
                        elide: Text.ElideRight
                    }

                    AccentButton {
                        Layout.preferredWidth: 132
                        Layout.preferredHeight: 40
                        text: root.selectedDevice.connected ? "Disconnect" : "Connect"
                        danger: root.selectedDevice.connected
                        enabled: root.selectedDevice.connected || root.deviceSupportsControl(root.selectedDevice.kind)
                        onClicked: root.selectedDevice.connected
                            ? root.disconnectDevice()
                            : root.connectDevice(root.selectedDevice.mac, root.selectedDevice.kind)
                    }
                }

                // Battery
                Card {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 196
                    visible: root.selectedIsAirPods()

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 18
                        spacing: 10

                        Label {
                            text: "BATTERY"
                            color: theme.textFaint
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                            font.letterSpacing: 1
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            spacing: 8

                            PodBattery {
                                Layout.fillWidth: true
                                shape: "left"
                                label: "Left"
                                level: root.batteryValue("left")
                                status: root.batteryStatus("left")
                            }
                            PodBattery {
                                Layout.fillWidth: true
                                shape: "case"
                                label: "Case"
                                level: root.batteryValue("case")
                                status: root.batteryStatus("case")
                            }
                            PodBattery {
                                Layout.fillWidth: true
                                shape: "right"
                                label: "Right"
                                level: root.batteryValue("right")
                                status: root.batteryStatus("right")
                            }
                        }
                    }
                }

                // Non-AirPods notice
                Card {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 120
                    visible: root.hasSelectedDevice() && !root.selectedIsAirPods()

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 18
                        spacing: 8
                        Label {
                            text: "No controls for this device"
                            color: theme.text
                            font.pixelSize: 16
                            font.weight: Font.DemiBold
                        }
                        Label {
                            text: "This device is detected, but only AirPods AACP controls are implemented right now."
                            color: theme.textDim
                            font.pixelSize: 13
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                    }
                }

                // Tabs
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    visible: root.selectedIsAirPods()

                    Repeater {
                        model: ["Controls", "Diagnostics", "Log"]
                        TabChip {
                            required property int index
                            required property string modelData
                            text: modelData
                            active: root.currentTab === index
                            onClicked: root.currentTab = index
                        }
                    }
                    Item { Layout.fillWidth: true }
                }

                // Tab content
                StackLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    visible: root.selectedIsAirPods()
                    currentIndex: root.currentTab

                    // --- Controls ---
                    ScrollView {
                        id: svControls
                        clip: true
                        contentWidth: availableWidth
                        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

                        ColumnLayout {
                            width: svControls.availableWidth
                            spacing: 16

                            Card {
                                Layout.fillWidth: true
                                implicitHeight: ncCol.implicitHeight + 36

                                ColumnLayout {
                                    id: ncCol
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    anchors.margins: 18
                                    spacing: 12
                                    Label {
                                        text: "Noise Control"
                                        color: theme.text
                                        font.pixelSize: 15
                                        font.weight: Font.DemiBold
                                    }
                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 8
                                        ModePill { text: "Off"; checked: root.airpods.noiseMode === "off"; Layout.fillWidth: true; onClicked: root.setNoiseMode("off") }
                                        ModePill { text: "ANC"; checked: root.airpods.noiseMode === "anc"; Layout.fillWidth: true; onClicked: root.setNoiseMode("anc") }
                                        ModePill { text: "Transparency"; checked: root.airpods.noiseMode === "transparency"; Layout.fillWidth: true; onClicked: root.setNoiseMode("transparency") }
                                        ModePill { text: "Adaptive"; checked: root.airpods.noiseMode === "adaptive"; Layout.fillWidth: true; onClicked: root.setNoiseMode("adaptive") }
                                    }
                                }
                            }

                            Card {
                                Layout.fillWidth: true
                                implicitHeight: tgCol.implicitHeight + 12

                                ColumnLayout {
                                    id: tgCol
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    anchors.margins: 6
                                    spacing: 0
                                    SettingRow {
                                        Layout.fillWidth: true
                                        title: "Conversation Awareness"
                                        subtitle: "Lower volume and enhance voices when you speak"
                                        checked: root.airpods.conversationAwareness === true
                                        onToggled: function(v) { root.setConversationAwareness(v) }
                                    }
                                    Rectangle { Layout.fillWidth: true; Layout.leftMargin: 12; Layout.rightMargin: 12; Layout.preferredHeight: 1; color: theme.border }
                                    SettingRow {
                                        Layout.fillWidth: true
                                        title: "Ear Detection"
                                        subtitle: "Pause playback when an earbud is removed"
                                        checked: root.airpods.earDetection === true
                                        onToggled: function(v) { root.setEarDetection(v) }
                                    }
                                }
                            }

                            Card {
                                Layout.fillWidth: true
                                implicitHeight: lsCol.implicitHeight + 36

                                ColumnLayout {
                                    id: lsCol
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    anchors.margins: 18
                                    spacing: 12
                                    Label {
                                        text: "Live Status"
                                        color: theme.text
                                        font.pixelSize: 15
                                        font.weight: Font.DemiBold
                                    }
                                    GridLayout {
                                        Layout.fillWidth: true
                                        columns: 3
                                        rowSpacing: 10
                                        columnSpacing: 10
                                        InfoTile { label: "Left ear"; value: root.pretty(root.airpods.leftEar); Layout.fillWidth: true }
                                        InfoTile { label: "Right ear"; value: root.pretty(root.airpods.rightEar); Layout.fillWidth: true }
                                        InfoTile { label: "Primary side"; value: root.pretty(root.airpods.primarySide); Layout.fillWidth: true }
                                        InfoTile { label: "Conversation"; value: root.pretty(root.airpods.conversationState); Layout.fillWidth: true }
                                        InfoTile { label: "Last stem"; value: root.pretty(root.airpods.lastStemPress); Layout.fillWidth: true }
                                        InfoTile { label: "Connection"; value: root.pretty(root.bleValue("connectionState")); Layout.fillWidth: true }
                                    }
                                }
                            }
                        }
                    }

                    // --- Diagnostics ---
                    ScrollView {
                        id: svDiag
                        clip: true
                        contentWidth: availableWidth
                        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

                        ColumnLayout {
                            width: svDiag.availableWidth
                            spacing: 16

                            Card {
                                Layout.fillWidth: true
                                implicitHeight: bleCol.implicitHeight + 36

                                ColumnLayout {
                                    id: bleCol
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    anchors.margins: 18
                                    spacing: 12
                                    RowLayout {
                                        Layout.fillWidth: true
                                        Label { text: "BLE Advertisement"; color: theme.text; font.pixelSize: 15; font.weight: Font.DemiBold; Layout.fillWidth: true }
                                        InfoBadge { text: "Transport: " + root.transport }
                                    }
                                    GridLayout {
                                        Layout.fillWidth: true
                                        columns: 3
                                        rowSpacing: 10
                                        columnSpacing: 10
                                        InfoTile { label: "Model"; value: root.bleValue("modelName"); Layout.fillWidth: true }
                                        InfoTile { label: "State"; value: root.pretty(root.bleValue("connectionState")); Layout.fillWidth: true }
                                        InfoTile { label: "RSSI"; value: root.bleValue("rssi"); Layout.fillWidth: true }
                                        InfoTile { label: "Source"; value: root.bleValue("sourceAddress"); Layout.fillWidth: true }
                                        InfoTile { label: "Left BLE"; value: root.bleBatteryText("left"); Layout.fillWidth: true }
                                        InfoTile { label: "Right BLE"; value: root.bleBatteryText("right"); Layout.fillWidth: true }
                                    }
                                }
                            }

                            Card {
                                Layout.fillWidth: true
                                implicitHeight: apCol.implicitHeight + 36

                                ColumnLayout {
                                    id: apCol
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    anchors.margins: 18
                                    spacing: 12
                                    Label { text: "AirPods State"; color: theme.text; font.pixelSize: 15; font.weight: Font.DemiBold }
                                    GridLayout {
                                        Layout.fillWidth: true
                                        columns: 3
                                        rowSpacing: 10
                                        columnSpacing: 10
                                        InfoTile { label: "Primary ear"; value: root.pretty(root.airpods.primaryEar); Layout.fillWidth: true }
                                        InfoTile { label: "Secondary ear"; value: root.pretty(root.airpods.secondaryEar); Layout.fillWidth: true }
                                        InfoTile { label: "Conv. level"; value: root.airpodsValue("conversationLevel"); Layout.fillWidth: true }
                                        InfoTile { label: "BLE keys"; value: root.airpodsCount("bleKeys"); Layout.fillWidth: true }
                                        InfoTile { label: "Info fields"; value: root.airpodsCount("deviceInfo"); Layout.fillWidth: true }
                                        InfoTile { label: "Color"; value: root.pretty(root.bleValue("color")); Layout.fillWidth: true }
                                    }
                                }
                            }
                        }
                    }

                    // --- Log ---
                    Card {
                        Layout.fillWidth: true
                        Layout.fillHeight: true

                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 18
                            spacing: 12

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8
                                Label { text: "Activity Log"; color: theme.text; font.pixelSize: 15; font.weight: Font.DemiBold; Layout.fillWidth: true }
                                GhostButton { text: "Log"; onClicked: root.debugLogTest() }
                                GhostButton { text: "Battery"; onClicked: root.debugAacpSample("battery") }
                                GhostButton { text: "Ear"; onClicked: root.debugAacpSample("ear") }
                                GhostButton { text: "Stem"; onClicked: root.debugAacpSample("stem") }
                                GhostButton { text: "CA"; onClicked: root.debugAacpSample("conversation") }
                            }

                            Rectangle {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                radius: 10
                                color: theme.bg
                                border.color: theme.border

                                ListView {
                                    anchors.fill: parent
                                    anchors.margins: 12
                                    clip: true
                                    spacing: 5
                                    model: logsModel
                                    delegate: Label {
                                        required property string message
                                        width: ListView.view.width
                                        text: message
                                        wrapMode: Text.Wrap
                                        font.family: "monospace"
                                        font.pixelSize: 12
                                        color: theme.textDim
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // ================= Components =================
    component Card: Rectangle {
        radius: 14
        color: theme.surface
        border.color: theme.border
        border.width: 1
    }

    component StatusPill: Rectangle {
        id: statusPill

        property bool online: false
        implicitWidth: 66
        implicitHeight: 24
        radius: 12
        color: online ? "#132a1c" : "#2a1414"
        border.color: online ? "#1f5637" : "#5a2626"

        RowLayout {
            anchors.centerIn: parent
            spacing: 6
            Rectangle {
                Layout.preferredWidth: 6
                Layout.preferredHeight: 6
                radius: 3
                color: statusPill.online ? theme.green : theme.red
            }
            Label {
                text: statusPill.online ? "Online" : "Offline"
                color: statusPill.online ? theme.green : theme.red
                font.pixelSize: 11
                font.weight: Font.DemiBold
            }
        }
    }

    component StatusDot: Rectangle {
        property bool active: false
        implicitWidth: 8
        implicitHeight: 8
        radius: 4
        color: active ? theme.green : theme.textFaint
    }

    component InfoBadge: Rectangle {
        property alias text: badgeLabel.text
        implicitWidth: badgeLabel.implicitWidth + 20
        implicitHeight: 24
        radius: 12
        color: theme.surface2
        border.color: theme.border
        Label {
            id: badgeLabel
            anchors.centerIn: parent
            color: theme.textDim
            font.pixelSize: 11
        }
    }

    component AccentButton: Button {
        id: ab
        property bool danger: false
        property bool busy: false
        implicitHeight: 40
        padding: 0

        background: Rectangle {
            radius: 10
            color: !ab.enabled ? theme.surface2
                 : ab.danger ? (ab.hovered ? "#ff5252" : theme.red)
                 : (ab.hovered ? "#5f8bff" : theme.accent)
            Behavior on color { ColorAnimation { duration: 120 } }
        }
        contentItem: Label {
            text: ab.text
            color: ab.enabled ? "#ffffff" : theme.textFaint
            font.pixelSize: 14
            font.weight: Font.DemiBold
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
    }

    component GhostButton: Button {
        id: gb
        implicitHeight: 30
        padding: 0
        leftPadding: 12
        rightPadding: 12
        background: Rectangle {
            radius: 8
            color: gb.hovered ? theme.hover : theme.surface2
            border.color: theme.border
        }
        contentItem: Label {
            text: gb.text
            color: theme.textDim
            font.pixelSize: 12
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
    }

    component TabChip: Button {
        id: tc
        property bool active: false
        implicitHeight: 34
        padding: 0
        leftPadding: 18
        rightPadding: 18
        background: Rectangle {
            radius: 9
            color: tc.active ? theme.accentSoft : (tc.hovered ? theme.hover : "transparent")
            border.color: tc.active ? theme.accent : "transparent"
        }
        contentItem: Label {
            text: tc.text
            color: tc.active ? "#9db8ff" : theme.textDim
            font.pixelSize: 13
            font.weight: tc.active ? Font.DemiBold : Font.Normal
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
    }

    component ModePill: Button {
        id: mp
        checkable: true
        implicitHeight: 40
        padding: 0
        // Equal-width segments: give every pill the same layout base so
        // fillWidth splits the row evenly regardless of label length.
        Layout.fillWidth: true
        Layout.preferredWidth: 1
        background: Rectangle {
            radius: 10
            color: mp.checked ? theme.accent : (mp.hovered ? theme.hover : theme.surface2)
            border.color: mp.checked ? theme.accent : theme.border
            Behavior on color { ColorAnimation { duration: 120 } }
        }
        contentItem: Label {
            text: mp.text
            color: mp.checked ? "#ffffff" : theme.textDim
            font.pixelSize: 13
            font.weight: mp.checked ? Font.DemiBold : Font.Normal
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
    }

    component InfoTile: Rectangle {
        id: infoTile

        property string label: ""
        property string value: ""
        implicitHeight: 52
        radius: 10
        color: theme.surface2
        border.color: theme.border

        ColumnLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 2
            Label {
                text: infoTile.label
                color: theme.textFaint
                font.pixelSize: 10
                font.weight: Font.DemiBold
                font.letterSpacing: 0.5
                Layout.fillWidth: true
                elide: Text.ElideRight
            }
            Label {
                text: infoTile.value
                color: theme.text
                font.pixelSize: 14
                font.weight: Font.Medium
                Layout.fillWidth: true
                elide: Text.ElideRight
            }
        }
    }

    component SettingRow: RowLayout {
        id: sr
        property string title: ""
        property string subtitle: ""
        property bool checked: false
        signal toggled(bool value)

        Layout.preferredHeight: 66
        spacing: 12

        Item { Layout.preferredWidth: 4 }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignVCenter
            spacing: 3
            Label {
                text: sr.title
                color: theme.text
                font.pixelSize: 14
                font.weight: Font.Medium
                Layout.fillWidth: true
                elide: Text.ElideRight
            }
            Label {
                text: sr.subtitle
                color: theme.textFaint
                font.pixelSize: 12
                Layout.fillWidth: true
                elide: Text.ElideRight
            }
        }

        Toggle {
            Layout.alignment: Qt.AlignVCenter
            checked: sr.checked
            onToggled: function(v) { sr.toggled(v) }
        }

        Item { Layout.preferredWidth: 6 }
    }

    component Toggle: Item {
        id: control
        property bool checked: false
        signal toggled(bool value)

        implicitWidth: 46
        implicitHeight: 26

        Rectangle {
            anchors.fill: parent
            radius: height / 2
            color: control.checked ? theme.accent : theme.track
            Behavior on color { ColorAnimation { duration: 140 } }
        }
        Rectangle {
            width: 20
            height: 20
            radius: 10
            y: 3
            x: control.checked ? control.width - width - 3 : 3
            color: "#ffffff"
            Behavior on x { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: control.toggled(!control.checked)
        }
    }

    // AirPods battery icon: a left/right earbud silhouette (mirrored) or the
    // charging case, filled bottom-up with a battery-level colour.
    component PodBattery: Item {
        id: pod
        property string shape: "left"   // "left" | "right" | "case"
        property string label: ""
        property var level: null
        property string status: "unknown"

        implicitHeight: 124

        readonly property bool known: level !== null && level !== undefined
        readonly property int pct: known ? level : 0
        readonly property bool charging: status === "charging"
        readonly property color fillColor: !known ? theme.track
            : pct <= 15 ? theme.red
            : pct <= 30 ? theme.amber
            : charging ? theme.green
            : theme.accent

        onKnownChanged: podCanvas.requestPaint()
        onPctChanged: podCanvas.requestPaint()
        onChargingChanged: podCanvas.requestPaint()
        onFillColorChanged: podCanvas.requestPaint()
        onShapeChanged: podCanvas.requestPaint()

        Column {
            anchors.centerIn: parent
            spacing: 8

            Canvas {
                id: podCanvas
                width: 54
                height: 62
                anchors.horizontalCenter: parent.horizontalCenter
                onPaint: {
                    var ctx = getContext("2d")
                    ctx.reset()
                    var W = width
                    var H = height

                    function budPath() {
                        var br = W * 0.30
                        var bcx = W * 0.40
                        var bcy = H * 0.30
                        var stemW = W * 0.28
                        var sr = stemW / 2
                        var sx = W * 0.30
                        var sTop = H * 0.26
                        var sBot = H * 0.94
                        ctx.beginPath()
                        ctx.moveTo(bcx + br, bcy)
                        ctx.arc(bcx, bcy, br, 0, 2 * Math.PI)
                        ctx.moveTo(sx + sr, sTop)
                        ctx.arcTo(sx + stemW, sTop, sx + stemW, sTop + sr, sr)
                        ctx.arcTo(sx + stemW, sBot, sx + stemW - sr, sBot, sr)
                        ctx.arcTo(sx, sBot, sx, sBot - sr, sr)
                        ctx.arcTo(sx, sTop, sx + sr, sTop, sr)
                        ctx.closePath()
                    }

                    function casePath() {
                        var x0 = W * 0.13
                        var x1 = W * 0.87
                        var y0 = H * 0.16
                        var y1 = H * 0.96
                        var r = W * 0.20
                        ctx.beginPath()
                        ctx.moveTo(x0 + r, y0)
                        ctx.arcTo(x1, y0, x1, y0 + r, r)
                        ctx.arcTo(x1, y1, x1 - r, y1, r)
                        ctx.arcTo(x0, y1, x0, y1 - r, r)
                        ctx.arcTo(x0, y0, x0 + r, y0, r)
                        ctx.closePath()
                    }

                    function buildPath() {
                        if (pod.shape === "case") {
                            casePath()
                        } else {
                            budPath()
                        }
                    }

                    if (pod.shape === "right") {
                        ctx.translate(W, 0)
                        ctx.scale(-1, 1)
                    }

                    // Fill the silhouette: dark track, then colour from the bottom.
                    buildPath()
                    ctx.save()
                    ctx.clip()
                    ctx.fillStyle = theme.track
                    ctx.fillRect(0, 0, W, H)
                    if (pod.known && pod.pct > 0) {
                        var fh = H * (pod.pct / 100)
                        ctx.fillStyle = pod.fillColor
                        ctx.fillRect(0, H - fh, W, fh)
                    }
                    ctx.restore()

                    // Outline
                    buildPath()
                    ctx.lineWidth = 2
                    ctx.lineJoin = "round"
                    ctx.strokeStyle = theme.borderStrong
                    ctx.stroke()

                    // Case lid seam
                    if (pod.shape === "case") {
                        ctx.beginPath()
                        ctx.moveTo(W * 0.13, H * 0.37)
                        ctx.lineTo(W * 0.87, H * 0.37)
                        ctx.lineWidth = 1.5
                        ctx.stroke()
                    }

                    // Charging bolt (drawn upright, ignoring any mirror transform)
                    if (pod.charging && pod.known) {
                        ctx.setTransform(1, 0, 0, 1, 0, 0)
                        var bx = W * 0.5
                        var by = H * 0.52
                        var s = H * 0.16
                        ctx.beginPath()
                        ctx.moveTo(bx + s * 0.25, by - s)
                        ctx.lineTo(bx - s * 0.55, by + s * 0.15)
                        ctx.lineTo(bx - s * 0.02, by + s * 0.15)
                        ctx.lineTo(bx - s * 0.25, by + s)
                        ctx.lineTo(bx + s * 0.6, by - s * 0.2)
                        ctx.lineTo(bx + s * 0.05, by - s * 0.2)
                        ctx.closePath()
                        ctx.fillStyle = "#ffffff"
                        ctx.fill()
                    }
                }
            }

            Label {
                anchors.horizontalCenter: parent.horizontalCenter
                text: pod.known ? (pod.pct + "%") : "—"
                color: theme.text
                font.pixelSize: 18
                font.weight: Font.DemiBold
            }

            Label {
                anchors.horizontalCenter: parent.horizontalCenter
                text: pod.label
                color: theme.textDim
                font.pixelSize: 12
            }
        }
    }

    component DeviceRow: Rectangle {
        id: dr
        property string macAddress: ""
        property string deviceName: ""
        property string deviceKind: "unknown"
        property bool isConnected: false
        property bool isSelected: false

        height: 64
        radius: 12
        color: isSelected ? theme.accentSoft : (rowArea.containsMouse ? theme.hover : theme.surface2)
        border.color: isSelected ? theme.accent : theme.border
        border.width: 1

        MouseArea {
            id: rowArea
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: root.setSelectedDevice(dr.macAddress, dr.deviceName, dr.deviceKind, dr.isConnected, false)
        }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 12

            Rectangle {
                Layout.preferredWidth: 36
                Layout.preferredHeight: 36
                radius: 10
                color: theme.surface
                border.color: theme.border
                DeviceGlyph {
                    anchors.centerIn: parent
                    width: 20
                    height: 20
                    kind: dr.deviceKind
                    stroke: dr.isSelected ? "#9db8ff" : theme.textDim
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3
                Label {
                    text: dr.deviceName
                    color: theme.text
                    font.pixelSize: 14
                    font.weight: Font.Medium
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                }
                RowLayout {
                    spacing: 6
                    StatusDot { active: dr.isConnected }
                    Label {
                        text: dr.isConnected ? "Connected" : root.kindLabel(dr.deviceKind)
                        color: theme.textFaint
                        font.pixelSize: 11
                    }
                }
            }
        }
    }

    // Minimal line-art glyph for device kinds
    component DeviceGlyph: Canvas {
        property string kind: "unknown"
        property color stroke: "#ffffff"

        onKindChanged: requestPaint()
        onStrokeChanged: requestPaint()
        onPaint: {
            var ctx = getContext("2d")
            ctx.reset()
            ctx.strokeStyle = stroke
            ctx.lineWidth = 1.8
            ctx.lineCap = "round"
            ctx.lineJoin = "round"

            if (kind === "airpods") {
                ctx.beginPath()
                ctx.arc(width * 0.30, height * 0.36, width * 0.16, Math.PI, Math.PI * 2)
                ctx.lineTo(width * 0.46, height * 0.80)
                ctx.moveTo(width * 0.14, height * 0.36)
                ctx.lineTo(width * 0.14, height * 0.72)
                ctx.stroke()
                ctx.beginPath()
                ctx.arc(width * 0.70, height * 0.36, width * 0.16, Math.PI, Math.PI * 2)
                ctx.lineTo(width * 0.86, height * 0.80)
                ctx.moveTo(width * 0.54, height * 0.36)
                ctx.lineTo(width * 0.54, height * 0.72)
                ctx.stroke()
            } else {
                ctx.beginPath()
                ctx.arc(width * 0.50, height * 0.50, width * 0.34, Math.PI * 1.05, Math.PI * 1.95)
                ctx.stroke()
                ctx.strokeRect(width * 0.16, height * 0.48, width * 0.14, height * 0.30)
                ctx.strokeRect(width * 0.70, height * 0.48, width * 0.14, height * 0.30)
            }
        }
    }
}
