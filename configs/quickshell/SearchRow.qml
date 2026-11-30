import QtQuick

Item {
    id: root

    required property var entry
    property bool current: false
    signal chosen

    readonly property var kinds: ({ track: "Track", album: "Album", playlist: "Playlist" })

    height: 34

    Rectangle {
        anchors.fill: parent
        radius: 8
        color: root.current ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.16) : area.containsMouse ? Qt.rgba(1, 1, 1, 0.05) : "transparent"
    }

    Row {
        anchors.fill: parent
        anchors.leftMargin: 10
        anchors.rightMargin: 10
        spacing: 10

        Text {
            id: kind
            anchors.verticalCenter: parent.verticalCenter
            width: 52
            text: root.kinds[root.entry.kind] ?? ""
            color: root.current ? Theme.accent : Theme.textDim
            font.family: Theme.fontUi
            font.pixelSize: 10
            font.weight: Font.DemiBold
        }

        Text {
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - kind.width - parent.spacing
            text: root.entry.subtitle === "" ? root.entry.title : `${root.entry.title}  ·  ${root.entry.subtitle}`
            color: Theme.text
            elide: Text.ElideRight
            font.family: Theme.fontUi
            font.pixelSize: 13
            font.weight: root.current ? Font.DemiBold : Font.Normal
        }
    }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: root.chosen()
    }
}
