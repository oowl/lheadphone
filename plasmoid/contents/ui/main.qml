import QtQuick
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid
import "." as Local

PlasmoidItem {
    id: root

    property string backendUrl: "http://127.0.0.1:8765"
    property bool backendOnline: false
    property bool refreshing: false
    property bool scanning: false
    property string errorText: ""
    property string applicationLaunchUrl: "lheadphone:open"
    property var devices: []
    property var selected: ({ "mac": null, "name": null, "kind": "unknown" })
    property var selectedDevice: ({ "mac": "", "name": "", "kind": "unknown", "connected": false })
    property var airpods: ({
        "noiseMode": "off",
        "battery": ({ "left": null, "right": null, "case": null }),
        "ble": null
    })

    Plasmoid.backgroundHints: PlasmaCore.Types.DefaultBackground | PlasmaCore.Types.ConfigurableBackground
    Plasmoid.title: i18n("LHeadphone")
    preferredRepresentation: Plasmoid.formFactor === PlasmaCore.Types.Planar ? fullRepresentation : compactRepresentation

    Layout.minimumWidth: Kirigami.Units.gridUnit * 2.8
    Layout.minimumHeight: Kirigami.Units.gridUnit

    switchWidth: Kirigami.Units.gridUnit * 18
    switchHeight: Kirigami.Units.gridUnit * 22

    toolTipMainText: deviceTitle()
    toolTipSubText: backendOnline
        ? i18n("L %1 / R %2 / Case %3", batteryText("left"), batteryText("right"), batteryText("case"))
        : i18n("Backend offline")

    function request(method, path, payload, callback) {
        var xhr = new XMLHttpRequest()
        root.refreshing = true
        xhr.onreadystatechange = function() {
            if (xhr.readyState !== 4) {
                return
            }

            root.refreshing = false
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
                root.backendOnline = false
                root.scanning = false
                root.errorText = xhr.status > 0 ? i18n("HTTP %1", xhr.status) : i18n("Backend offline")
            }
        }

        xhr.open(method, root.backendUrl + path)
        xhr.setRequestHeader("Content-Type", "application/json")
        xhr.send(payload === undefined || payload === null ? "" : JSON.stringify(payload))
    }

    function applyState(data) {
        var state = data && data.state ? data.state : data
        if (!state) {
            return
        }

        root.devices = state.devices || []
        root.selected = state.selected || root.selected
        root.airpods = state.airpods || root.airpods
        root.selectedDevice = root.resolveSelectedDevice(root.devices, root.selected)
    }

    function resolveSelectedDevice(deviceList, selectedState) {
        var targetMac = selectedState && selectedState.mac ? selectedState.mac : ""
        var firstAirPods = null

        for (var i = 0; i < deviceList.length; i++) {
            var device = deviceList[i]
            if (targetMac.length > 0 && device.mac === targetMac) {
                return normalizedDevice(device)
            }
            if (!firstAirPods && device.kind === "airpods") {
                firstAirPods = device
            }
        }

        if (targetMac.length > 0) {
            return {
                "mac": targetMac,
                "name": selectedState.name || "AirPods",
                "kind": selectedState.kind || "airpods",
                "connected": false
            }
        }

        if (firstAirPods) {
            return normalizedDevice(firstAirPods)
        }

        return { "mac": "", "name": "", "kind": "unknown", "connected": false }
    }

    function normalizedDevice(device) {
        return {
            "mac": device.mac || "",
            "name": device.name || "AirPods",
            "kind": device.kind || "unknown",
            "connected": device.connected === true
        }
    }

    function refreshState() {
        root.request("GET", "/api/state", null, root.applyState)
    }

    function scanDevices() {
        root.scanning = true
        root.request("POST", "/api/scan", {}, function(data) {
            root.scanning = false
            root.applyState(data)
        })
    }

    function connectSelected() {
        if (!hasSelectedDevice()) {
            return
        }
        root.request("POST", "/api/connect", {
            "mac": root.selectedDevice.mac,
            "kind": root.selectedDevice.kind
        }, root.applyState)
    }

    function disconnectSelected() {
        root.request("POST", "/api/disconnect", {}, root.applyState)
    }

    function setNoiseMode(mode) {
        root.request("POST", "/api/airpods/noise-mode", { "mode": mode }, root.applyState)
    }

    function openApplication() {
        var launched = Qt.openUrlExternally(root.applicationLaunchUrl)
        if (!launched) {
            root.errorText = i18n("Could not open LHeadphone")
        }
    }

    function hasSelectedDevice() {
        return root.selectedDevice && root.selectedDevice.mac && root.selectedDevice.mac.length > 0
    }

    function selectedIsAirPods() {
        return hasSelectedDevice() && root.selectedDevice.kind === "airpods"
    }

    function deviceTitle() {
        if (hasSelectedDevice()) {
            return root.selectedDevice.name || i18n("AirPods")
        }
        return i18n("LHeadphone")
    }

    function batteryValue(part) {
        var battery = root.airpods && root.airpods.battery ? root.airpods.battery : {}
        var value = battery[part]
        return value === null || value === undefined ? null : value
    }

    function batteryText(part) {
        var value = batteryValue(part)
        return value === null || value === undefined ? "--" : i18n("%1%", value)
    }

    function batteryStatus(part) {
        var battery = root.airpods && root.airpods.battery ? root.airpods.battery : {}
        return battery[part + "Status"] || "unknown"
    }

    function compactBatteryText() {
        var left = batteryValue("left")
        var right = batteryValue("right")
        var caseBattery = batteryValue("case")
        var values = []
        if (left !== null && left !== undefined) values.push(left)
        if (right !== null && right !== undefined) values.push(right)
        if (caseBattery !== null && caseBattery !== undefined) values.push(caseBattery)
        if (values.length === 0) {
            return "--"
        }
        var min = values[0]
        for (var i = 1; i < values.length; i++) {
            min = Math.min(min, values[i])
        }
        return i18n("%1%", min)
    }

    function pretty(value) {
        if (value === null || value === undefined || value === "" || value === "unknown") {
            return i18nc("@info:status", "Unknown")
        }
        var text = value.toString().replace(/_/g, " ")
        return text.charAt(0).toUpperCase() + text.slice(1)
    }

    function noiseModeLabel(mode) {
        if (mode === "anc") return i18nc("@option noise mode", "Noise Cancellation")
        if (mode === "transparency") return i18nc("@option noise mode", "Transparency")
        if (mode === "adaptive") return i18nc("@option noise mode", "Adaptive")
        return i18nc("@option noise mode", "Off")
    }

    Component.onCompleted: root.refreshState()

    Timer {
        interval: 2500
        running: true
        repeat: true
        onTriggered: root.refreshState()
    }

    compactRepresentation: Local.CompactRepresentation {
        rootItem: root
    }

    fullRepresentation: Local.FullRepresentation {
        rootItem: root
    }
}
