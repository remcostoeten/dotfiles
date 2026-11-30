pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    id: root

    property string query: ""
    property var results: []
    property string error: ""
    property bool busy: false
    readonly property bool needsLogin: error === "login"
    readonly property string script: Quickshell.shellPath("spotify-search.py")

    onQueryChanged: {
        if (query.trim() === "") {
            debounce.stop();
            search.running = false;
            results = [];
            error = "";
            busy = false;
            return;
        }
        busy = true;
        debounce.restart();
    }

    function type(text) {
        query += text;
        NotchState.cursor = 0;
    }

    function erase() {
        query = query.slice(0, -1);
        NotchState.cursor = 0;
    }

    function clear() {
        query = "";
    }

    function play(entry) {
        if (entry)
            opener.exec(["playerctl", "-p", "spotify", "open", entry.uri]);
    }

    function login() {
        loginProcess.running = true;
    }

    function load(text) {
        const parsed = JSON.parse(text);
        error = parsed.error ?? "";
        results = parsed.results ?? [];
        busy = false;
        NotchState.cursor = 0;
    }

    Timer {
        id: debounce
        interval: 300
        onTriggered: {
            search.running = false;
            search.command = [root.script, root.query.trim()];
            search.running = true;
        }
    }

    Process {
        id: search
        stdout: StdioCollector {
            onStreamFinished: root.load(text)
        }
    }

    Process {
        id: opener
    }

    Process {
        id: loginProcess
        command: [root.script, "login"]
        onExited: {
            if (root.query.trim() !== "")
                debounce.restart();
        }
    }
}
