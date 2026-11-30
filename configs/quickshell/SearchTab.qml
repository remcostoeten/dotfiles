import QtQuick

Column {
    id: root

    readonly property string status: SpotifySearch.needsLogin ? "Press Enter to log in to Spotify" : SpotifySearch.error !== "" ? SpotifySearch.error : SpotifySearch.busy ? "Searching" : SpotifySearch.query.trim() === "" ? "Type to search Spotify" : SpotifySearch.results.length === 0 ? "No results" : ""

    spacing: 10

    function rowAt(index) {
        return rows.itemAt(index);
    }

    Rectangle {
        width: root.width
        height: 34
        radius: 8
        color: Qt.rgba(1, 1, 1, 0.06)
        border.width: 1
        border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.5)

        Text {
            anchors.verticalCenter: parent.verticalCenter
            anchors.left: parent.left
            anchors.leftMargin: 12
            anchors.right: parent.right
            anchors.rightMargin: 12
            text: SpotifySearch.query === "" ? "Search Spotify" : SpotifySearch.query + "▏"
            color: SpotifySearch.query === "" ? Theme.textDim : Theme.text
            elide: Text.ElideLeft
            font.family: Theme.fontUi
            font.pixelSize: 13
        }
    }

    Text {
        visible: root.status !== ""
        text: root.status
        color: Theme.textDim
        font.family: Theme.fontUi
        font.pixelSize: 12
    }

    Repeater {
        id: rows
        model: SpotifySearch.results

        SearchRow {
            required property var modelData
            required property int index

            width: root.width
            entry: modelData
            current: index === NotchState.cursor
            onChosen: {
                NotchState.cursor = index;
                SpotifySearch.play(modelData);
            }
        }
    }
}
