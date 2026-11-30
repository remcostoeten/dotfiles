pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    id: root

    property bool open: false
    property bool keyboardOpened: false
    property int cursor: 0

    readonly property var actions: [
        {
            id: "sleep",
            label: "Sleep",
            glyph: Theme.glyphSleep,
            key: "1",
            destructive: false,
            command: ["systemctl", "suspend"]
        },
        {
            id: "restart",
            label: "Restart",
            glyph: Theme.glyphRestart,
            key: "2",
            destructive: false,
            command: ["systemctl", "reboot"]
        },
        {
            id: "bios",
            label: "Boot into BIOS",
            glyph: Theme.glyphBios,
            key: "3",
            destructive: false,
            command: ["systemctl", "reboot", "--firmware-setup"]
        },
        {
            id: "shutdown",
            label: "Shut down",
            glyph: Theme.glyphPower,
            key: "4",
            destructive: true,
            command: ["systemctl", "poweroff"]
        }
    ]

    onOpenChanged: {
        if (root.open) {
            NotchState.open = false;
            root.cursor = 0;
        } else {
            root.keyboardOpened = false;
        }
    }

    Connections {
        target: NotchState

        function onOpenChanged() {
            if (NotchState.open)
                PowerState.open = false;
        }
    }

    function toggle() {
        root.open = !root.open;
    }

    function close() {
        root.open = false;
    }

    function run(action) {
        if (!action)
            return;
        root.open = false;
        Quickshell.execDetached(action.command);
    }

    IpcHandler {
        target: "power"

        function toggle(): void {
            root.keyboardOpened = !root.open;
            root.open = !root.open;
        }

        function close(): void {
            root.open = false;
        }
    }
}
