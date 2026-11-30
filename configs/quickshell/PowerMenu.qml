import QtQuick

Item {
    id: root

    readonly property int radius: 16
    readonly property int padding: 10

    width: 224
    height: Math.ceil(layout.implicitHeight + 2 * root.padding)
    opacity: PowerState.open ? 1 : 0
    visible: opacity > 0.01
    enabled: PowerState.open

    Behavior on opacity {
        NumberAnimation {
            duration: PowerState.open ? 180 : 100
            easing.type: Easing.OutCubic
        }
    }

    Behavior on y {
        NumberAnimation {
            duration: PowerState.open ? 200 : 110
            easing.type: Easing.OutCubic
        }
    }

    Keys.onPressed: event => {
        if (!PowerState.open)
            return;
        const key = event.key;
        const count = PowerState.actions.length;
        if (key === Qt.Key_Escape) {
            PowerState.close();
        } else if (key === Qt.Key_Up || key === Qt.Key_K) {
            PowerState.cursor = (PowerState.cursor - 1 + count) % count;
        } else if (key === Qt.Key_Down || key === Qt.Key_J) {
            PowerState.cursor = (PowerState.cursor + 1) % count;
        } else if (key === Qt.Key_Return || key === Qt.Key_Enter || key === Qt.Key_Space) {
            PowerState.run(PowerState.actions[PowerState.cursor]);
        } else if (key >= Qt.Key_1 && key <= Qt.Key_4) {
            PowerState.run(PowerState.actions[key - Qt.Key_1]);
        } else {
            return;
        }
        event.accepted = true;
    }

    Rectangle {
        anchors.fill: parent
        radius: root.radius
        border.width: 1
        border.color: Qt.rgba(1, 1, 1, 0.16)
        gradient: Gradient {
            GradientStop {
                position: 0
                color: Qt.rgba(Theme.glassTint.r, Theme.glassTint.g, Theme.glassTint.b, Theme.glassOpacityOpen - 0.08)
            }
            GradientStop {
                position: 1
                color: Qt.rgba(Theme.glassTint.r, Theme.glassTint.g, Theme.glassTint.b, Theme.glassOpacityOpen + 0.08)
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: 1
        radius: root.radius - 1
        color: "transparent"
        border.width: 2
        border.color: Theme.glassSheen
    }

    Column {
        id: layout
        x: root.padding
        y: root.padding
        width: root.width - 2 * root.padding
        spacing: 4

        Repeater {
            model: PowerState.actions

            Column {
                id: entry

                required property var modelData
                required property int index
                readonly property bool current: PowerState.cursor === index

                width: layout.width
                spacing: 4

                Item {
                    visible: Boolean(entry.modelData.destructive)
                    width: parent.width
                    height: 5

                    Rectangle {
                        anchors.centerIn: parent
                        width: parent.width - 8
                        height: 1
                        color: Qt.rgba(1, 1, 1, 0.08)
                    }
                }

                Item {
                    id: row
                    width: parent.width
                    height: 36

                    readonly property bool active: entry.current || area.containsMouse

                    Rectangle {
                        anchors.fill: parent
                        radius: 9
                        color: row.active ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.16) : "transparent"
                        border.width: row.active ? 1 : 0
                        border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.45)

                        Behavior on color {
                            ColorAnimation {
                                duration: 100
                            }
                        }
                    }

                    Row {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        spacing: 10

                        Text {
                            id: glyph
                            anchors.verticalCenter: parent.verticalCenter
                            width: 20
                            horizontalAlignment: Text.AlignHCenter
                            text: entry.modelData.glyph
                            color: row.active ? Theme.accent : entry.modelData.destructive ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.85) : Theme.textDim
                            font.family: Theme.fontGlyph
                            font.pixelSize: 16

                            Behavior on color {
                                ColorAnimation {
                                    duration: 100
                                }
                            }
                        }

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - glyph.width - keyBadge.width - 2 * parent.spacing
                            text: entry.modelData.label
                            color: Theme.text
                            elide: Text.ElideRight
                            font.family: Theme.fontUi
                            font.pixelSize: 13
                            font.weight: row.active ? Font.DemiBold : Font.Medium
                        }

                        Rectangle {
                            id: keyBadge
                            anchors.verticalCenter: parent.verticalCenter
                            width: 18
                            height: 18
                            radius: 4
                            color: row.active ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.16) : Qt.rgba(1, 1, 1, 0.05)
                            border.width: 1
                            border.color: row.active ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.5) : Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.16)

                            Text {
                                anchors.centerIn: parent
                                text: entry.modelData.key
                                color: row.active ? Theme.accent : Theme.textDim
                                font.family: Theme.fontUi
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                            }
                        }
                    }

                    MouseArea {
                        id: area
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onEntered: PowerState.cursor = entry.index
                        onClicked: PowerState.run(entry.modelData)
                    }
                }
            }
        }

        Text {
            topPadding: 4
            leftPadding: 10
            width: parent.width
            text: "↑↓ select  ·  Enter run  ·  Esc close"
            color: Theme.textDim
            font.family: Theme.fontUi
            font.pixelSize: 10
        }
    }
}
