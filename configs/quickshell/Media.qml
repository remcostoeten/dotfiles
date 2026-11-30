pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Mpris

Singleton {
    id: root

    readonly property var players: Mpris.players.values
    readonly property MprisPlayer playingNow: players.find(candidate => candidate.isPlaying) ?? null
    property MprisPlayer chosen: null
    property MprisPlayer lastActive: null
    readonly property MprisPlayer player: [chosen, playingNow, lastActive].find(candidate => candidate && players.includes(candidate)) ?? players[0] ?? null
    readonly property int playerIndex: players.indexOf(player)
    readonly property bool playing: player?.isPlaying ?? false
    readonly property bool active: (player?.trackTitle ?? "") !== ""
    readonly property string trackLine: [player?.trackTitle ?? "", player?.trackArtist ?? ""].filter(part => part !== "").join("  ·  ")
    readonly property string artUrl: player?.trackArtUrl ?? ""
    readonly property bool hasLength: (player?.lengthSupported ?? false) && player.length > 0
    readonly property real progress: hasLength ? Math.min(1, player.position / player.length) : 0
    readonly property bool canSeek: hasLength && (player?.canSeek ?? false)
    readonly property var silence: [0, 0, 0, 0, 0, 0, 0, 0]
    property var levels: silence

    onPlayingNowChanged: Qt.callLater(root.follow)

    function follow() {
        if (!root.playingNow)
            return;
        root.lastActive = root.playingNow;
        if (root.chosen !== root.playingNow)
            root.chosen = null;
    }

    function cyclePlayer(delta) {
        if (players.length < 2)
            return;
        root.chosen = players[(playerIndex + delta + players.length) % players.length];
    }

    function seekTo(fraction) {
        if (root.canSeek)
            root.player.position = Math.max(0, Math.min(1, fraction)) * root.player.length;
    }

    function seekBy(seconds) {
        if (root.canSeek)
            root.player.position = Math.max(0, Math.min(root.player.length, root.player.position + seconds));
    }

    function formatTime(seconds) {
        const whole = Math.max(0, Math.floor(seconds));
        return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
    }

    function parseLevels(line) {
        const values = line.split(";").filter(value => value !== "").map(value => Number(value) / 100);
        return values.length === silence.length ? values : levels;
    }

    Process {
        running: root.playing
        command: [Quickshell.shellPath("cava-follow")]
        stdout: SplitParser {
            onRead: line => root.levels = root.parseLevels(line)
        }
        onRunningChanged: {
            if (!running)
                root.levels = root.silence;
        }
    }

    Timer {
        interval: 1000
        repeat: true
        running: root.playing && NotchState.open
        onTriggered: root.player.positionChanged()
    }
}
