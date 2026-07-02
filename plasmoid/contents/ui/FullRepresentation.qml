import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import "." as Local

Controls.Pane {
    id: full

    required property var rootItem

    Layout.minimumWidth: Kirigami.Units.gridUnit * 18
    Layout.preferredWidth: Kirigami.Units.gridUnit * 20
    Layout.minimumHeight: layout.implicitHeight + full.topPadding + full.bottomPadding
    Layout.preferredHeight: layout.implicitHeight + full.topPadding + full.bottomPadding

    padding: Kirigami.Units.largeSpacing * 1.5

    ColumnLayout {
        id: layout
        anchors.fill: parent
        spacing: Kirigami.Units.largeSpacing * 1.5

        // Header: device identity + refresh
        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.largeSpacing

            Local.AirPodsGlyph {
                Layout.preferredWidth: Kirigami.Units.iconSizes.medium
                Layout.preferredHeight: Kirigami.Units.iconSizes.medium
                shape: "pair"
                stroke: full.rootItem.backendOnline
                    ? Kirigami.Theme.textColor
                    : Kirigami.Theme.disabledTextColor
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0

                Kirigami.Heading {
                    Layout.fillWidth: true
                    level: 4
                    text: full.rootItem.deviceTitle()
                    elide: Text.ElideRight
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: Kirigami.Units.smallSpacing

                    Rectangle {
                        Layout.alignment: Qt.AlignVCenter
                        Layout.preferredWidth: Kirigami.Units.smallSpacing
                        Layout.preferredHeight: Kirigami.Units.smallSpacing
                        radius: width / 2
                        color: !full.rootItem.backendOnline ? Kirigami.Theme.disabledTextColor
                            : full.rootItem.selectedDevice.connected ? Kirigami.Theme.positiveTextColor
                            : Kirigami.Theme.neutralTextColor
                    }

                    Controls.Label {
                        Layout.fillWidth: true
                        text: full.rootItem.backendOnline
                            ? (full.rootItem.selectedDevice.connected ? i18n("Connected") : i18n("Not connected"))
                            : i18n("Backend offline")
                        color: Kirigami.Theme.disabledTextColor
                        font.pointSize: Kirigami.Theme.smallFont.pointSize
                        elide: Text.ElideRight
                    }
                }
            }

            Controls.ToolButton {
                icon.name: "view-refresh"
                text: i18nc("@action", "Refresh")
                display: Controls.AbstractButton.IconOnly
                onClicked: full.rootItem.refreshState()

                Controls.ToolTip.visible: hovered
                Controls.ToolTip.text: i18nc("@action", "Refresh")
            }
        }

        // Primary actions
        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing

            Controls.Button {
                Layout.fillWidth: true
                text: full.rootItem.scanning ? i18nc("@action", "Scanning...") : i18nc("@action", "Scan")
                icon.name: "view-list-devices"
                enabled: !full.rootItem.scanning
                onClicked: full.rootItem.scanDevices()
            }

            Controls.Button {
                Layout.fillWidth: true
                text: full.rootItem.selectedDevice.connected
                    ? i18nc("@action", "Disconnect")
                    : i18nc("@action", "Connect")
                icon.name: full.rootItem.selectedDevice.connected ? "network-disconnect" : "network-connect"
                highlighted: !full.rootItem.selectedDevice.connected
                enabled: full.rootItem.hasSelectedDevice()
                onClicked: full.rootItem.selectedDevice.connected
                    ? full.rootItem.disconnectSelected()
                    : full.rootItem.connectSelected()
            }

            Controls.Button {
                Layout.fillWidth: true
                text: i18nc("@action", "Open App")
                icon.name: "window-new"
                onClicked: full.rootItem.openApplication()
            }
        }

        Kirigami.Separator { Layout.fillWidth: true }

        // Battery
        ColumnLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing

            Kirigami.Heading {
                level: 5
                text: i18nc("@title", "Battery")
                opacity: 0.7
            }

            GridLayout {
                Layout.fillWidth: true
                columns: 3
                columnSpacing: Kirigami.Units.largeSpacing
                rowSpacing: Kirigami.Units.largeSpacing

                Local.BatteryCard {
                    Layout.fillWidth: true
                    shape: "left"
                    title: i18nc("@label battery", "Left")
                    valueText: full.rootItem.batteryText("left")
                    statusText: full.rootItem.pretty(full.rootItem.batteryStatus("left"))
                    level: full.rootItem.batteryValue("left")
                }

                Local.BatteryCard {
                    Layout.fillWidth: true
                    shape: "case"
                    title: i18nc("@label battery", "Case")
                    valueText: full.rootItem.batteryText("case")
                    statusText: full.rootItem.pretty(full.rootItem.batteryStatus("case"))
                    level: full.rootItem.batteryValue("case")
                }

                Local.BatteryCard {
                    Layout.fillWidth: true
                    shape: "right"
                    title: i18nc("@label battery", "Right")
                    valueText: full.rootItem.batteryText("right")
                    statusText: full.rootItem.pretty(full.rootItem.batteryStatus("right"))
                    level: full.rootItem.batteryValue("right")
                }
            }
        }

        Kirigami.Separator { Layout.fillWidth: true }

        // Noise control
        ColumnLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing

            Kirigami.Heading {
                level: 5
                text: i18nc("@title", "Noise Control")
                opacity: 0.7
            }

            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: Kirigami.Units.smallSpacing
                rowSpacing: Kirigami.Units.smallSpacing

                Repeater {
                    model: [
                        { "label": i18nc("@option noise mode", "Off"), "mode": "off", "icon": "audio-volume-high" },
                        { "label": i18nc("@option noise mode", "ANC"), "mode": "anc", "icon": "audio-headphones" },
                        { "label": i18nc("@option noise mode", "Transparency"), "mode": "transparency", "icon": "audio-input-microphone" },
                        { "label": i18nc("@option noise mode", "Adaptive"), "mode": "adaptive", "icon": "media-playlist-shuffle" }
                    ]

                    Controls.Button {
                        required property var modelData

                        Layout.fillWidth: true
                        text: modelData.label
                        icon.name: modelData.icon
                        checkable: true
                        checked: full.rootItem.airpods.noiseMode === modelData.mode
                        enabled: full.rootItem.selectedIsAirPods() && full.rootItem.selectedDevice.connected
                        onClicked: full.rootItem.setNoiseMode(modelData.mode)
                    }
                }
            }
        }

        Controls.Label {
            Layout.fillWidth: true
            visible: full.rootItem.errorText.length > 0
            text: full.rootItem.errorText
            color: Kirigami.Theme.negativeTextColor
            font.pointSize: Kirigami.Theme.smallFont.pointSize
            wrapMode: Text.Wrap
        }
    }
}
