import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kwin as KWin
import org.kde.plasma.core as PlasmaCore

KWin.TabBoxSwitcher {
    id: tabBox

    property string scope: "all"
    property var shownRows: []
    property var windowsByKey: ({})
    property int lastShownRow: 0

    function isOnDesktops(window, desktopIds) {
        if (!window || window.onAllDesktops) {
            return true;
        }
        return Array.from(window.desktops).some((desktop) => desktopIds.includes(desktop.id));
    }

    function indexWindows() {
        const windows = {};
        Array.from(KWin.Workspace.stackingOrder).forEach((window) => {
            windows[String(window.internalId)] = window;
        });
        windowsByKey = windows;
    }

    function rowWindows() {
        const rows = [];
        for (let row = 0; row < windowKeys.count; row++) {
            const item = windowKeys.objectAt(row);
            rows.push(item ? windowsByKey[item.windowKey] : undefined);
        }
        return rows;
    }

    function scopedRows() {
        const windows = rowWindows();
        const allRows = windows.map((_, row) => row);
        if (scope === "all") {
            return allRows;
        }
        const currentId = KWin.Workspace.currentDesktop.id;
        const elsewhere = windows.find((window) => window && !isOnDesktops(window, [currentId]));
        if (scope === "currentAndPrevious") {
            return allRows.filter((row) => windows[row] === elsewhere || isOnDesktops(windows[row], [currentId]));
        }
        const desktopIds = elsewhere ? [currentId].concat(Array.from(elsewhere.desktops).map((desktop) => desktop.id)) : [currentId];
        return allRows.filter((row) => isOnDesktops(windows[row], desktopIds));
    }

    function refresh() {
        try {
            indexWindows();
            shownRows = scopedRows();
        } catch (error) {
            console.warn("tabbox switcher: showing every window,", error);
            shownRows = Array.from({ length: windowKeys.count }, (_, row) => row);
        }
    }

    function nextShownRow(row, forward) {
        const count = windowKeys.count;
        for (let step = 1; step < count; step++) {
            const candidate = (row + (forward ? step : count - step)) % count;
            if (shownRows.includes(candidate)) {
                return candidate;
            }
        }
        return row;
    }

    function desktopNamesFor(windowKey) {
        const window = windowsByKey[windowKey];
        if (!window || isOnDesktops(window, [KWin.Workspace.currentDesktop.id])) {
            return "";
        }
        return Array.from(window.desktops).map((desktop) => desktop.name).join(", ");
    }

    onAboutToShow: {
        refresh();
        if (!shownRows.includes(currentIndex)) {
            const reverseStart = windowKeys.count > 2 && currentIndex === windowKeys.count - 1;
            currentIndex = nextShownRow(currentIndex, !reverseStart);
        }
        lastShownRow = currentIndex;
    }

    onVisibleChanged: {
        if (visible && shownRows.length === 0) {
            Qt.callLater(refresh);
        }
    }

    onCurrentIndexChanged: {
        if (!visible) {
            return;
        }
        if (shownRows.includes(currentIndex)) {
            lastShownRow = currentIndex;
            return;
        }
        currentIndex = nextShownRow(currentIndex, currentIndex === (lastShownRow + 1) % windowKeys.count);
    }

    Connections {
        target: tabBox.model
        function onModelReset() {
            Qt.callLater(() => {
                tabBox.refresh();
                if (tabBox.visible && tabBox.shownRows.length > 0 && !tabBox.shownRows.includes(tabBox.currentIndex)) {
                    tabBox.currentIndex = tabBox.nextShownRow(tabBox.currentIndex, true);
                }
            });
        }
    }

    Instantiator {
        id: windowKeys

        model: tabBox.model

        delegate: QtObject {
            readonly property string windowKey: String(windowId)
        }
    }

    Instantiator {
        active: tabBox.visible

        delegate: PlasmaCore.Dialog {
            visible: true
            location: PlasmaCore.Types.Floating
            flags: Qt.ToolTip | Qt.X11BypassWindowManagerHint
            backgroundHints: PlasmaCore.Dialog.NoBackground
            x: tabBox.screenGeometry.x + (tabBox.screenGeometry.width - content.width) / 2
            y: tabBox.screenGeometry.y + (tabBox.screenGeometry.height - content.height) / 2

            mainItem: FocusScope {
                id: content

                width: panel.width + shadowMargin * 2
                height: panel.height + shadowMargin * 2

                readonly property int shadowMargin: Kirigami.Units.gridUnit * 2
                readonly property int padding: Kirigami.Units.largeSpacing * 2
                readonly property int spacing: Kirigami.Units.smallSpacing * 2
                readonly property int cellPadding: Kirigami.Units.smallSpacing * 2
                readonly property int captionHeight: Kirigami.Units.iconSizes.smallMedium
                readonly property real screenRatio: tabBox.screenGeometry.height > 0 ? tabBox.screenGeometry.width / tabBox.screenGeometry.height : 16 / 9
                readonly property int count: tabBox.shownRows.length
                readonly property var grid: layoutFor(count)

                function layoutFor(count) {
                    const items = Math.max(1, count);
                    const maxWidth = tabBox.screenGeometry.width * 0.9 - padding * 2;
                    const maxHeight = tabBox.screenGeometry.height * 0.8 - padding * 2;
                    const preferredUnits = items <= 3 ? 16 : items <= 8 ? 13 : 11;
                    let grid;
                    for (let units = preferredUnits; units >= 6; units--) {
                        const thumbnailWidth = Kirigami.Units.gridUnit * units;
                        const thumbnailHeight = Math.round(thumbnailWidth / screenRatio);
                        const cellWidth = thumbnailWidth + cellPadding * 2;
                        const cellHeight = thumbnailHeight + spacing + captionHeight + cellPadding * 2;
                        const fit = Math.max(1, Math.floor((maxWidth + spacing) / (cellWidth + spacing)));
                        const rows = Math.ceil(items / fit);
                        const columns = Math.ceil(items / rows);
                        grid = { thumbnailWidth, thumbnailHeight, cellWidth, cellHeight, columns, rows };
                        if (rows * cellHeight + (rows - 1) * spacing <= maxHeight) {
                            break;
                        }
                    }
                    return grid;
                }

                function move(key) {
                    const slot = tabBox.shownRows.indexOf(tabBox.currentIndex);
                    if (slot < 0) {
                        return;
                    }
                    const columns = grid.columns;
                    const lastRowStart = (grid.rows - 1) * columns;
                    let next = slot;
                    if (key === Qt.Key_Right) {
                        next = (slot + 1) % count;
                    } else if (key === Qt.Key_Left) {
                        next = (slot - 1 + count) % count;
                    } else if (key === Qt.Key_Down) {
                        next = slot + columns < count ? slot + columns : slot % columns;
                    } else if (key === Qt.Key_Up) {
                        next = slot - columns >= 0 ? slot - columns : Math.min(count - 1, lastRowStart + slot % columns);
                    }
                    tabBox.currentIndex = tabBox.shownRows[next];
                }

                focus: true
                Kirigami.Theme.colorSet: Kirigami.Theme.View
                Kirigami.Theme.inherit: false

                Keys.onPressed: (event) => {
                    if ([Qt.Key_Left, Qt.Key_Right, Qt.Key_Up, Qt.Key_Down].includes(event.key)) {
                        move(event.key);
                        event.accepted = true;
                    } else if ((event.key === Qt.Key_Q || event.key === Qt.Key_Delete) && !event.isAutoRepeat && count > 0 && tabBox.currentIndex >= 0) {
                        tabBox.model.close(tabBox.currentIndex);
                        event.accepted = true;
                    }
                }

                Kirigami.ShadowedRectangle {
                    id: panel

                    anchors.centerIn: parent
                    width: content.count === 0
                        ? Kirigami.Units.gridUnit * 16
                        : content.grid.columns * content.grid.cellWidth + (content.grid.columns - 1) * content.spacing + content.padding * 2
                    height: content.count === 0
                        ? Kirigami.Units.gridUnit * 7
                        : content.grid.rows * content.grid.cellHeight + (content.grid.rows - 1) * content.spacing + content.padding * 2
                    radius: Kirigami.Units.largeSpacing * 2
                    color: Qt.alpha(Kirigami.Theme.backgroundColor, 0.97)
                    border.width: 1
                    border.color: Qt.alpha(Kirigami.Theme.textColor, 0.1)
                    shadow.size: Kirigami.Units.gridUnit * 1.5
                    shadow.yOffset: Kirigami.Units.smallSpacing * 1.5
                    shadow.color: Qt.rgba(0, 0, 0, 0.45)

                    Item {
                        anchors.fill: parent
                        anchors.margins: content.padding

                        Repeater {
                            model: tabBox.model

                            delegate: Item {
                                id: cell

                                readonly property string windowKey: String(windowId)
                                readonly property int slot: tabBox.shownRows.indexOf(index)
                                readonly property bool isCurrent: index === tabBox.currentIndex
                                readonly property string desktopNames: tabBox.visible ? tabBox.desktopNamesFor(windowKey) : ""
                                readonly property int row: Math.floor(slot / content.grid.columns)
                                readonly property int column: slot % content.grid.columns
                                readonly property int rowItems: Math.min(content.grid.columns, content.count - row * content.grid.columns)

                                visible: slot >= 0
                                width: content.grid.cellWidth
                                height: content.grid.cellHeight
                                x: (column + (content.grid.columns - rowItems) / 2) * (width + content.spacing)
                                y: row * (height + content.spacing)

                                Accessible.name: model.caption
                                Accessible.role: Accessible.ListItem

                                HoverHandler {
                                    id: cellHover
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    onClicked: tabBox.model.activate(index)
                                }

                                Rectangle {
                                    anchors.fill: parent
                                    radius: Kirigami.Units.largeSpacing + Kirigami.Units.smallSpacing
                                    color: cell.isCurrent
                                        ? Qt.alpha(Kirigami.Theme.highlightColor, 0.14)
                                        : cellHover.hovered ? Qt.alpha(Kirigami.Theme.textColor, 0.06) : "transparent"
                                    border.width: cell.isCurrent ? 2 : 0
                                    border.color: Kirigami.Theme.highlightColor

                                    Behavior on color {
                                        ColorAnimation {
                                            duration: Kirigami.Units.shortDuration
                                        }
                                    }
                                }

                                Rectangle {
                                    x: content.cellPadding
                                    y: content.cellPadding
                                    width: content.grid.thumbnailWidth
                                    height: content.grid.thumbnailHeight
                                    radius: Kirigami.Units.smallSpacing * 1.5
                                    color: Qt.alpha(Kirigami.Theme.textColor, 0.04)

                                    KWin.WindowThumbnail {
                                        anchors.fill: parent
                                        wId: windowId
                                        opacity: model.minimized === true ? 0.3 : 1
                                    }

                                    Kirigami.Icon {
                                        anchors.centerIn: parent
                                        width: Kirigami.Units.iconSizes.huge
                                        height: width
                                        visible: model.minimized === true
                                        source: model.icon
                                    }

                                    Rectangle {
                                        anchors.left: parent.left
                                        anchors.top: parent.top
                                        anchors.margins: Kirigami.Units.smallSpacing * 1.5
                                        width: desktopLabel.implicitWidth + Kirigami.Units.largeSpacing * 1.5
                                        height: desktopLabel.implicitHeight + Kirigami.Units.smallSpacing
                                        radius: height / 2
                                        visible: cell.desktopNames !== ""
                                        color: Qt.alpha(Kirigami.Theme.backgroundColor, 0.9)
                                        border.width: 1
                                        border.color: Qt.alpha(Kirigami.Theme.textColor, 0.12)

                                        Text {
                                            id: desktopLabel

                                            anchors.centerIn: parent
                                            text: cell.desktopNames
                                            color: Kirigami.Theme.textColor
                                            font.pointSize: Kirigami.Theme.smallFont.pointSize
                                        }
                                    }

                                    Rectangle {
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        anchors.margins: Kirigami.Units.smallSpacing * 1.5
                                        width: Kirigami.Units.iconSizes.smallMedium + Kirigami.Units.smallSpacing
                                        height: width
                                        radius: width / 2
                                        visible: model.closeable === true && (cell.isCurrent || cellHover.hovered)
                                        color: closeArea.containsMouse ? Kirigami.Theme.negativeTextColor : Qt.alpha(Kirigami.Theme.backgroundColor, 0.9)
                                        border.width: 1
                                        border.color: Qt.alpha(Kirigami.Theme.textColor, 0.12)

                                        Kirigami.Icon {
                                            anchors.centerIn: parent
                                            width: Kirigami.Units.iconSizes.small
                                            height: width
                                            source: "window-close-symbolic"
                                            isMask: true
                                            color: closeArea.containsMouse ? Kirigami.Theme.backgroundColor : Kirigami.Theme.textColor
                                        }

                                        MouseArea {
                                            id: closeArea

                                            anchors.fill: parent
                                            hoverEnabled: true
                                            onClicked: tabBox.model.close(index)
                                        }
                                    }
                                }

                                RowLayout {
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.bottom: parent.bottom
                                    anchors.margins: content.cellPadding
                                    height: content.captionHeight
                                    spacing: Kirigami.Units.smallSpacing * 1.5

                                    Kirigami.Icon {
                                        Layout.preferredWidth: content.captionHeight
                                        Layout.preferredHeight: content.captionHeight
                                        source: model.icon
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: model.caption
                                        elide: Text.ElideRight
                                        maximumLineCount: 1
                                        color: cell.isCurrent ? Kirigami.Theme.textColor : Qt.alpha(Kirigami.Theme.textColor, 0.7)
                                        font.weight: cell.isCurrent ? Font.DemiBold : Font.Normal
                                    }
                                }
                            }
                        }

                        Kirigami.PlaceholderMessage {
                            anchors.centerIn: parent
                            width: parent.width
                            icon.source: "edit-none"
                            text: "No open windows"
                            visible: content.count === 0
                        }
                    }
                }
            }
        }
    }
}
