import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import "." as Local

Rectangle {
    id: card

    property string shape: "left"
    property string title: ""
    property string valueText: "--"
    property string statusText: ""
    property var level: null

    readonly property bool known: level !== null && level !== undefined
    readonly property real pct: known ? Math.max(0, Math.min(100, Number(level))) : 0
    readonly property color accent: pct <= 15 ? Kirigami.Theme.negativeTextColor
        : pct <= 30 ? Kirigami.Theme.neutralTextColor
        : Kirigami.Theme.highlightColor

    implicitHeight: content.implicitHeight + Kirigami.Units.largeSpacing * 2
    radius: Kirigami.Units.cornerRadius * 1.5
    color: Qt.rgba(Kirigami.Theme.textColor.r, Kirigami.Theme.textColor.g, Kirigami.Theme.textColor.b, 0.06)
    border.width: 1
    border.color: Qt.rgba(Kirigami.Theme.textColor.r, Kirigami.Theme.textColor.g, Kirigami.Theme.textColor.b, 0.10)

    ColumnLayout {
        id: content
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        anchors.margins: Kirigami.Units.largeSpacing
        spacing: Kirigami.Units.smallSpacing

        Local.AirPodsGlyph {
            Layout.alignment: Qt.AlignHCenter
            Layout.preferredWidth: Kirigami.Units.iconSizes.smallMedium
            Layout.preferredHeight: Kirigami.Units.iconSizes.smallMedium
            shape: card.shape
            stroke: card.known ? Kirigami.Theme.textColor : Kirigami.Theme.disabledTextColor
            opacity: card.known ? 1.0 : 0.6
        }

        Controls.Label {
            Layout.fillWidth: true
            text: card.valueText
            horizontalAlignment: Text.AlignHCenter
            font.weight: Font.DemiBold
            font.pointSize: Kirigami.Theme.defaultFont.pointSize * 1.15
            color: card.known ? Kirigami.Theme.textColor : Kirigami.Theme.disabledTextColor
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 5
            Layout.topMargin: Kirigami.Units.smallSpacing / 2
            Layout.bottomMargin: Kirigami.Units.smallSpacing / 2
            radius: height / 2
            color: Qt.rgba(Kirigami.Theme.textColor.r, Kirigami.Theme.textColor.g, Kirigami.Theme.textColor.b, 0.12)
            clip: true

            Rectangle {
                anchors.left: parent.left
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                width: parent.width * card.pct / 100
                radius: height / 2
                color: card.accent
                visible: card.known

                Behavior on width {
                    NumberAnimation {
                        duration: Kirigami.Units.longDuration
                        easing.type: Easing.OutCubic
                    }
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 0

            Controls.Label {
                Layout.fillWidth: true
                text: card.title
                font.weight: Font.DemiBold
                font.pointSize: Kirigami.Theme.smallFont.pointSize
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
            }

            Controls.Label {
                Layout.fillWidth: true
                text: card.statusText
                color: Kirigami.Theme.disabledTextColor
                font.pointSize: Kirigami.Theme.smallFont.pointSize
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
            }
        }
    }
}
