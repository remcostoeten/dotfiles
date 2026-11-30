import QtQuick

Column {
    id: root

    readonly property var pages: ({ playing: playingPage, output: outputPage, apps: appsPage, input: inputPage, search: searchPage })
    readonly property var outputRows: Machine.routeAll ? [...Machine.sinks.slice(0, 1), ...Machine.exceptions, "add", ...Machine.sinks.slice(1)] : Machine.sinks
    readonly property var rows: ({ playing: [], output: outputRows, apps: Machine.appStreams, input: Machine.sources, search: SpotifySearch.results })[NotchState.tab]
    readonly property var zoneHints: ({
            controls: "Space play  ·  ←→ hl prev next  ·  ↑↓ jk volume  ·  P player  ·  Tab seek bar  ·  1-5 tabs  ·  Esc close",
            seek: "←→ hl seek 5s  ·  Shift 10s  ·  Space play  ·  Tab volume  ·  1-5 tabs  ·  Esc close",
            volume: "←→ ↑↓ volume  ·  Shift 10%  ·  Space M mute  ·  Tab next  ·  1-5 tabs  ·  Esc close",
            players: "←→ hl choose player  ·  Space play  ·  Tab controls  ·  1-5 tabs  ·  Esc close"
        })
    readonly property var hints: ({
            output: Machine.routeAll ? "↑↓ select  ·  ←→ volume  ·  Enter default or edit  ·  A route all audio here  ·  X drop exception  ·  M mute  ·  Esc close" : "↑↓ select  ·  ←→ volume  ·  Enter default  ·  A route all audio here  ·  M mute  ·  Tab next row  ·  1-5 tabs  ·  Esc close",
            apps: "↑↓ select  ·  ←→ volume  ·  Enter output  ·  M mute  ·  Tab next row  ·  1-5 tabs  ·  Esc close",
            input: "↑↓ select  ·  ←→ volume  ·  Enter default  ·  M mute  ·  Tab next row  ·  1-5 tabs  ·  Esc close",
            search: "Type to search  ·  ↑↓ select  ·  Enter play  ·  Ctrl+U clear  ·  Tab next result  ·  1-5 tabs  ·  Esc clear or close",
            picker: "↑↓ choose output  ·  Enter move  ·  Esc back",
            appPicker: "↑↓ choose app  ·  Enter pick its output  ·  Esc back"
        })

    spacing: 14

    function handleKey(event) {
        const key = event.key;
        const step = event.modifiers & Qt.ShiftModifier ? 0.1 : 0.05;
        if (NotchState.tab === "search" && key !== Qt.Key_Tab && key !== Qt.Key_Backtab && handleSearchKey(event))
            return true;
        if (key === Qt.Key_Escape) {
            if (NotchState.picking)
                NotchState.closePicker();
            else
                NotchState.open = false;
            return true;
        }
        if (key === Qt.Key_Tab || key === Qt.Key_Backtab) {
            const delta = key === Qt.Key_Backtab || event.modifiers & Qt.ShiftModifier ? -1 : 1;
            if (NotchState.tab === "playing")
                NotchState.stepZone(delta);
            else if (!NotchState.picking && root.rows.length > 0)
                NotchState.cursor = (NotchState.cursor + delta + root.rows.length) % root.rows.length;
            return true;
        }
        if (key >= Qt.Key_1 && key <= Qt.Key_5) {
            NotchState.focusTab(NotchState.tabs[key - Qt.Key_1]);
            return true;
        }
        if (NotchState.tab === "playing")
            return handlePlayingKey(key, step);
        if (NotchState.picking)
            return handlePickerKey(key);
        return handleListKey(key, step);
    }

    function handleSearchKey(event) {
        const key = event.key;
        const results = SpotifySearch.results;
        if (key === Qt.Key_Escape && SpotifySearch.query !== "")
            SpotifySearch.clear();
        else if (key === Qt.Key_Escape)
            return false;
        else if (key === Qt.Key_Up)
            NotchState.cursor = Math.max(0, NotchState.cursor - 1);
        else if (key === Qt.Key_Down)
            NotchState.cursor = Math.min(Math.max(0, results.length - 1), NotchState.cursor + 1);
        else if (key === Qt.Key_Return || key === Qt.Key_Enter) {
            if (SpotifySearch.needsLogin)
                SpotifySearch.login();
            else
                SpotifySearch.play(results[NotchState.cursor]);
        } else if (key === Qt.Key_Backspace)
            SpotifySearch.erase();
        else if (key === Qt.Key_U && event.modifiers & Qt.ControlModifier)
            SpotifySearch.clear();
        else if (event.text.length > 0 && event.text >= " " && !(event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)))
            SpotifySearch.type(event.text);
        else
            return false;
        return true;
    }

    function restartOrPrevious(player) {
        if (player.position > 3 && player.canSeek)
            player.position = 0;
        else if (player.canGoPrevious)
            player.previous();
        else if (player.canSeek)
            player.position = 0;
    }

    function handlePlayingKey(key, step) {
        const player = Media.player;
        const zone = NotchState.zone;
        const left = key === Qt.Key_Left || key === Qt.Key_H;
        const right = key === Qt.Key_Right || key === Qt.Key_L;
        const up = key === Qt.Key_Up || key === Qt.Key_K;
        const down = key === Qt.Key_Down || key === Qt.Key_J;
        const press = key === Qt.Key_Space || key === Qt.Key_Return || key === Qt.Key_Enter;
        if (zone === "volume" && (right || up))
            Machine.nudgeVolume(step);
        else if (zone === "volume" && (left || down))
            Machine.nudgeVolume(-step);
        else if (zone === "volume" && press)
            Machine.toggleMute();
        else if (zone === "seek" && (left || right))
            Media.seekBy((right ? 1 : -1) * step * 100);
        else if (zone === "players" && (left || right))
            Media.cyclePlayer(right ? 1 : -1);
        else if (press && player?.canTogglePlaying)
            player.togglePlaying();
        else if (left) {
            if (player)
                restartOrPrevious(player);
        } else if (right) {
            if (player?.canGoNext)
                player.next();
        } else if (up)
            Machine.nudgeVolume(step);
        else if (down)
            Machine.nudgeVolume(-step);
        else if (key === Qt.Key_Comma)
            Media.seekBy(-step * 100);
        else if (key === Qt.Key_Period)
            Media.seekBy(step * 100);
        else if (key === Qt.Key_P)
            Media.cyclePlayer(1);
        else if (key === Qt.Key_M)
            Machine.toggleMute();
        else
            return false;
        return true;
    }

    function handleListKey(key, step) {
        if (root.rows.length === 0)
            return false;
        NotchState.cursor = Math.min(NotchState.cursor, root.rows.length - 1);
        const node = root.rows[NotchState.cursor];
        const volumeUp = key === Qt.Key_Right || key === Qt.Key_L;
        const volumeDown = key === Qt.Key_Left || key === Qt.Key_H;
        if (key === Qt.Key_Up || key === Qt.Key_K)
            NotchState.cursor = Math.max(0, NotchState.cursor - 1);
        else if (key === Qt.Key_Down || key === Qt.Key_J)
            NotchState.cursor = Math.min(root.rows.length - 1, NotchState.cursor + 1);
        else if (volumeDown)
            Machine.setNodeVolume(node, (node.audio?.volume ?? 0) - step);
        else if (volumeUp)
            Machine.setNodeVolume(node, (node.audio?.volume ?? 0) + step);
        else if (key === Qt.Key_M)
            Machine.toggleNodeMute(node);
        else if (key === Qt.Key_A && NotchState.tab === "output" && Machine.sinks.includes(node))
            Machine.toggleRouteAll(node);
        else if ((key === Qt.Key_X || key === Qt.Key_Delete || key === Qt.Key_Backspace) && node?.app !== undefined)
            Machine.setException(node, null);
        else if (key === Qt.Key_Return || key === Qt.Key_Enter || key === Qt.Key_Space)
            activate(node);
        else
            return false;
        return true;
    }

    function handlePickerKey(key) {
        const options = NotchState.addingException ? Machine.exceptionCandidates : NotchState.pickingSubject !== null ? Machine.outputsFor(NotchState.pickingSubject) : Machine.sinks;
        const option = options[NotchState.pickCursor];
        if (key === Qt.Key_Up || key === Qt.Key_K)
            NotchState.pickCursor = Math.max(0, NotchState.pickCursor - 1);
        else if (key === Qt.Key_Down || key === Qt.Key_J)
            NotchState.pickCursor = Math.min(options.length - 1, NotchState.pickCursor + 1);
        else if (key !== Qt.Key_Return && key !== Qt.Key_Enter && key !== Qt.Key_Space)
            return false;
        else if (option === undefined)
            return true;
        else if (NotchState.addingException)
            NotchState.openExceptionPicker(option);
        else if (NotchState.pickingSubject !== null) {
            Machine.setException(NotchState.pickingSubject, option);
            NotchState.closePicker();
        } else {
            Machine.pickOutput(NotchState.pickingStream, option);
            NotchState.closePicker();
        }
        return true;
    }

    function activate(node) {
        if (NotchState.tab === "output" && node === "add")
            NotchState.openAppPicker();
        else if (NotchState.tab === "output" && node?.app !== undefined)
            NotchState.openExceptionPicker(node);
        else if (NotchState.tab === "output")
            Machine.setDefaultSink(node);
        else if (NotchState.tab === "input")
            Machine.setDefaultSource(node);
        else
            NotchState.openPicker(node);
    }

    function reveal() {
        const row = page.item ? page.item.rowAt(NotchState.cursor) : null;
        if (!row)
            return;
        const top = row.mapToItem(page, 0, 0).y - 8;
        const bottom = top + row.height + 16;
        if (top < scroller.contentY)
            scroller.contentY = Math.max(0, top);
        else if (bottom > scroller.contentY + scroller.height)
            scroller.contentY = Math.min(scroller.contentHeight - scroller.height, bottom - scroller.height);
    }

    Connections {
        target: NotchState

        function onCursorChanged() {
            root.reveal();
        }

        function onTabChanged() {
            scroller.contentY = 0;
        }
    }

    Component {
        id: playingPage
        PlayingTab {}
    }

    Component {
        id: outputPage
        OutputTab {}
    }

    Component {
        id: appsPage
        AppsTab {}
    }

    Component {
        id: inputPage
        InputTab {}
    }

    Component {
        id: searchPage
        SearchTab {}
    }

    PanelTabs {}

    Flickable {
        id: scroller
        width: root.width
        height: Math.min(page.height, Theme.panelMaxContent)
        contentHeight: page.height
        interactive: page.height > height
        boundsBehavior: Flickable.StopAtBounds
        clip: true

        Loader {
            id: page
            width: scroller.width
            sourceComponent: root.pages[NotchState.tab]
        }
    }

    Text {
        width: root.width
        text: NotchState.tab === "playing" && !NotchState.picking ? root.zoneHints[NotchState.zone] ?? "" : root.hints[NotchState.addingException ? "appPicker" : NotchState.picking ? "picker" : NotchState.tab]
        color: Theme.textDim
        wrapMode: Text.WordWrap
        font.family: Theme.fontUi
        font.pixelSize: 10
    }
}
