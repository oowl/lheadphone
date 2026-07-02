import QtQuick
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import "." as Local

Item {
    id: compact

    required property var rootItem
    readonly property int compactIconSize: Math.round(Math.max(14, Math.min(Kirigami.Units.iconSizes.small, compact.height > 0 ? compact.height - Kirigami.Units.smallSpacing : Kirigami.Units.iconSizes.small)))
    readonly property int batteryIconWidth: Math.max(6, Math.round(compact.compactIconSize * 0.34))
    readonly property int batteryIconHeight: Math.max(11, Math.round(compact.compactIconSize * 0.72))

    Layout.minimumWidth: Kirigami.Units.gridUnit * 2.7
    Layout.minimumHeight: Kirigami.Units.gridUnit
    Layout.preferredWidth: Kirigami.Units.gridUnit * 2.9
    Layout.preferredHeight: Kirigami.Units.gridUnit
    Layout.maximumWidth: Kirigami.Units.gridUnit * 3.05

    implicitWidth: Layout.preferredWidth
    implicitHeight: Layout.preferredHeight

    RowLayout {
        anchors.centerIn: parent
        spacing: Math.max(1, Kirigami.Units.smallSpacing / 3)

        Local.MiniBatteryIcon {
            Layout.preferredWidth: compact.batteryIconWidth
            Layout.preferredHeight: compact.batteryIconHeight
            level: compact.rootItem.batteryValue("left")
            active: compact.rootItem.backendOnline
        }

        Local.AirPodsGlyph {
            Layout.preferredWidth: compact.compactIconSize
            Layout.preferredHeight: compact.compactIconSize
            shape: "pair"
            stroke: compact.rootItem.backendOnline
                ? Kirigami.Theme.textColor
                : Kirigami.Theme.disabledTextColor
        }

        Local.MiniBatteryIcon {
            Layout.preferredWidth: compact.batteryIconWidth
            Layout.preferredHeight: compact.batteryIconHeight
            level: compact.rootItem.batteryValue("right")
            active: compact.rootItem.backendOnline
        }
    }

    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: compact.rootItem.expanded = !compact.rootItem.expanded
    }
}
