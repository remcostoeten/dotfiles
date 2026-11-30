import QtQuick
import Quickshell.Services.Mpris

Item {
    id: root

    readonly property Item target: ({ controls: controlsRow, seek: seekBar, volume: volumeRow, players: playersRow })[NotchState.zone] ?? controlsRow
    readonly property rect targetRect: {
        const item = root.target;
        void [item.x, item.y, item.width, item.height, item.visible, mediaRow.y, infoColumn.x, infoColumn.height, column.height, root.width];
        const point = item.mapToItem(root, 0, 0);
        const extra = item === seekBar ? infoColumn.spacing + times.height : 0;
        return Qt.rect(point.x, point.y, item.width, item.height + extra);
    }

    implicitHeight: column.implicitHeight

    function rowAt(index) {
        return null;
    }

    Rectangle {
        readonly property real fromX: Math.max(0, root.targetRect.x - 10)
        readonly property real toX: Math.min(root.width, root.targetRect.x + root.targetRect.width + 10)

        x: fromX
        y: root.targetRect.y - 6
        width: toX - fromX
        height: root.targetRect.height + 12
        radius: 10
        color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.12)
        border.width: 1
        border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.45)
        visible: root.target.visible

        Behavior on x {
            NumberAnimation {
                duration: 160
                easing.type: Easing.OutCubic
            }
        }

        Behavior on y {
            NumberAnimation {
                duration: 160
                easing.type: Easing.OutCubic
            }
        }

        Behavior on width {
            NumberAnimation {
                duration: 160
                easing.type: Easing.OutCubic
            }
        }

        Behavior on height {
            NumberAnimation {
                duration: 160
                easing.type: Easing.OutCubic
            }
        }
    }

    Column {
        id: column

        width: root.width
        topPadding: 6
        bottomPadding: 6
        spacing: 16

        Row {
            id: mediaRow
            visible: Media.player !== null
            width: root.width
            spacing: 16

            CoverArt {
                id: art
                size: 88
            }

            Column {
                id: infoColumn
                width: parent.width - art.width - parent.spacing
                spacing: 6

                Text {
                    width: parent.width
                    text: Media.player?.trackTitle || "Nothing playing"
                    color: Theme.text
                    font.family: Theme.fontUi
                    font.pixelSize: 14
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                }

                Text {
                    width: parent.width
                    text: Media.player?.trackArtist || Media.player?.identity || ""
                    color: Theme.textDim
                    font.family: Theme.fontUi
                    font.pixelSize: 12
                    elide: Text.ElideRight
                }

                Item {
                    id: seekBar
                    width: parent.width
                    height: 18
                    visible: Media.hasLength

                    property real dragFraction: -1
                    readonly property bool lit: seekArea.containsMouse || dragFraction >= 0 || NotchState.zone === "seek"
                    readonly property real shown: dragFraction >= 0 ? dragFraction : Media.progress

                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width
                        height: seekBar.lit ? 5 : 3
                        radius: height / 2
                        color: Theme.track

                        Rectangle {
                            width: parent.width * seekBar.shown
                            height: parent.height
                            radius: parent.radius
                            color: seekBar.lit ? Theme.accent : Theme.text
                        }
                    }

                    MouseArea {
                        id: seekArea
                        anchors.fill: parent
                        enabled: Media.canSeek
                        hoverEnabled: true
                        preventStealing: true
                        cursorShape: Qt.PointingHandCursor
                        onPressed: mouse => seekBar.dragFraction = Math.max(0, Math.min(1, mouse.x / width))
                        onPositionChanged: mouse => {
                            if (pressed)
                                seekBar.dragFraction = Math.max(0, Math.min(1, mouse.x / width));
                        }
                        onReleased: {
                            Media.seekTo(seekBar.dragFraction);
                            seekBar.dragFraction = -1;
                        }
                        onCanceled: seekBar.dragFraction = -1
                    }
                }

                Item {
                    id: times
                    width: parent.width
                    height: elapsed.implicitHeight
                    visible: Media.hasLength

                    Text {
                        id: elapsed
                        text: Media.formatTime(seekBar.shown * (Media.player?.length ?? 0))
                        color: Theme.textDim
                        font.family: Theme.fontUi
                        font.pixelSize: 10
                        font.features: ({ "tnum": 1 })
                    }

                    Text {
                        anchors.right: parent.right
                        text: Media.formatTime(Media.player?.length ?? 0)
                        color: Theme.textDim
                        font.family: Theme.fontUi
                        font.pixelSize: 10
                        font.features: ({ "tnum": 1 })
                    }
                }

                Row {
                    id: controlsRow
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: 22

                    GlyphButton {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: Media.player?.shuffleSupported ?? false
                        text: Theme.glyphShuffle
                        font.pixelSize: 15
                        color: Media.player?.shuffle ? Theme.accent : Theme.textDim
                        onClicked: Media.player.shuffle = !Media.player.shuffle
                    }

                    GlyphButton {
                        anchors.verticalCenter: parent.verticalCenter
                        text: Theme.glyphPrevious
                        enabled: Media.player?.canGoPrevious ?? false
                        onClicked: Media.player.previous()
                    }

                    GlyphButton {
                        anchors.verticalCenter: parent.verticalCenter
                        text: Media.playing ? Theme.glyphPause : Theme.glyphPlay
                        font.pixelSize: 22
                        enabled: Media.player?.canTogglePlaying ?? false
                        onClicked: Media.player.togglePlaying()
                    }

                    GlyphButton {
                        anchors.verticalCenter: parent.verticalCenter
                        text: Theme.glyphNext
                        enabled: Media.player?.canGoNext ?? false
                        onClicked: Media.player.next()
                    }

                    GlyphButton {
                        readonly property int loop: Media.player?.loopState ?? MprisLoopState.None

                        anchors.verticalCenter: parent.verticalCenter
                        visible: Media.player?.loopSupported ?? false
                        text: loop === MprisLoopState.Track ? Theme.glyphRepeatOnce : Theme.glyphRepeat
                        font.pixelSize: 15
                        color: loop === MprisLoopState.None ? Theme.textDim : Theme.accent
                        onClicked: Media.player.loopState = loop === MprisLoopState.None ? MprisLoopState.Playlist : loop === MprisLoopState.Playlist ? MprisLoopState.Track : MprisLoopState.None
                    }
                }
            }
        }

        Row {
            id: playersRow
            width: root.width
            visible: Media.players.length > 1
            spacing: 8

            Repeater {
                model: Media.players

                Rectangle {
                    required property var modelData
                    readonly property bool current: modelData === Media.player

                    width: label.implicitWidth + 20
                    height: 22
                    radius: 11
                    color: current && NotchState.zone === "players" ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.2) : current ? Theme.track : chip.containsMouse ? Qt.rgba(1, 1, 1, 0.06) : "transparent"

                    Text {
                        id: label
                        anchors.centerIn: parent
                        text: (parent.modelData.isPlaying ? Theme.glyphPlay + " " : "") + (parent.modelData.identity || "Player")
                        color: parent.current ? Theme.text : Theme.textDim
                        font.family: Theme.fontUi
                        font.pixelSize: 11
                    }

                    MouseArea {
                        id: chip
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Media.chosen = parent.modelData
                    }
                }
            }
        }

        Text {
            visible: Media.player === null
            width: root.width
            text: "Nothing playing"
            color: Theme.textDim
            font.family: Theme.fontUi
            font.pixelSize: 13
        }

        Row {
            id: volumeRow
            width: root.width
            spacing: 12

            GlyphButton {
                id: speaker
                anchors.verticalCenter: parent.verticalCenter
                text: Machine.muted ? Theme.glyphMuted : Theme.glyphVolume
                onClicked: Machine.toggleMute()
            }

            VolumeSlider {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - speaker.width - percent.width - 2 * parent.spacing
                level: Machine.volume
                muted: Machine.muted
                lit: NotchState.zone === "volume"
                onMoved: value => Machine.setVolume(value)
            }

            Text {
                id: percent
                anchors.verticalCenter: parent.verticalCenter
                width: 34
                text: `${Math.round(Machine.volume * 100)}%`
                color: NotchState.zone === "volume" ? Theme.accent : Theme.textDim
                font.family: Theme.fontUi
                font.pixelSize: 12
                horizontalAlignment: Text.AlignRight
            }
        }
    }
}
