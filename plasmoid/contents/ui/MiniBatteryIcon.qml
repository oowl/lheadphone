import QtQuick

import org.kde.kirigami as Kirigami

Item {
    id: battery

    property var level: null
    property bool active: true

    readonly property bool known: level !== null && level !== undefined && !isNaN(Number(level))
    readonly property real pct: known ? Math.max(0, Math.min(100, Number(level))) : 0
    readonly property color greenColor: Qt.rgba(0.25, 0.78, 0.30, 1)
    readonly property color shellColor: active
        ? greenColor
        : Kirigami.Theme.disabledTextColor
    readonly property color fillColor: active && known
        ? greenColor
        : Qt.rgba(Kirigami.Theme.disabledTextColor.r, Kirigami.Theme.disabledTextColor.g, Kirigami.Theme.disabledTextColor.b, 0.45)

    implicitWidth: 6
    implicitHeight: 11

    Rectangle {
        id: body

        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: battery.height - cap.height + 1
        radius: Math.max(2, width * 0.28)
        color: "transparent"
        border.width: 1
        border.color: Qt.rgba(battery.shellColor.r, battery.shellColor.g, battery.shellColor.b, battery.active ? 0.90 : 0.35)
        clip: true

        Rectangle {
            anchors.left: parent.left
            anchors.bottom: parent.bottom
            anchors.margins: 1
            width: parent.width - 2
            height: Math.max(0, (parent.height - 2) * battery.pct / 100)
            radius: Math.max(1, width * 0.18)
            color: battery.fillColor
        }
    }

    Rectangle {
        id: cap

        anchors.horizontalCenter: body.horizontalCenter
        anchors.bottom: body.top
        anchors.bottomMargin: -1
        width: Math.max(3, body.width * 0.50)
        height: 2
        radius: 1
        color: Qt.rgba(battery.shellColor.r, battery.shellColor.g, battery.shellColor.b, battery.active ? 0.90 : 0.35)
    }
}
