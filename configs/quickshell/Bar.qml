import QtQuick
import QtQuick.Shapes
import Quickshell
import Quickshell.Wayland

PanelWindow {
    id: window

    readonly property bool overlayOpen: NotchState.open || PowerState.open

    anchors {
        top: true
        left: true
        right: true
        bottom: window.overlayOpen
    }
    implicitHeight: Theme.windowHeight
    exclusionMode: ExclusionMode.Normal
    exclusiveZone: Theme.band
    color: "transparent"
    WlrLayershell.namespace: "quickshell-bar"
    WlrLayershell.layer: WlrLayer.Top
    WlrLayershell.keyboardFocus: !window.overlayOpen ? WlrKeyboardFocus.None : (NotchState.open ? NotchState.keyboardOpened : PowerState.keyboardOpened) ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.OnDemand
    mask: Region {
        Region {
            item: band
        }
        Region {
            item: notch
        }
        Region {
            item: powerMenuMask
        }
        Region {
            item: backdrop
        }
    }

    BackgroundEffect.blurRegion: Region {
        Region {
            width: band.width
            height: band.height
        }
        Region {
            x: notch.x + Theme.flare
            width: notch.bodyWidth
            height: notch.bodyHeight
            bottomLeftRadius: notch.radius
            bottomRightRadius: notch.radius
        }
        Region {
            x: notch.x
            width: Theme.flare
            height: Theme.flare

            Region {
                shape: RegionShape.Ellipse
                intersection: Intersection.Subtract
                x: notch.x - Theme.flare
                width: 2 * Theme.flare
                height: 2 * Theme.flare
            }
        }
        Region {
            x: notch.x + notch.width - Theme.flare
            width: Theme.flare
            height: Theme.flare

            Region {
                shape: RegionShape.Ellipse
                intersection: Intersection.Subtract
                x: notch.x + notch.width - Theme.flare
                width: 2 * Theme.flare
                height: 2 * Theme.flare
            }
        }
        Region {
            x: powerMenu.x
            y: powerMenu.y
            width: powerMenu.visible ? powerMenu.width : 0
            height: powerMenu.visible ? powerMenu.height : 0
            topLeftRadius: powerMenu.radius
            topRightRadius: powerMenu.radius
            bottomLeftRadius: powerMenu.radius
            bottomRightRadius: powerMenu.radius
        }
    }

    Connections {
        target: PowerState

        function onOpenChanged() {
            if (PowerState.open)
                powerMenu.forceActiveFocus();
        }
    }

    Connections {
        target: NotchState

        function onOpenChanged() {
            if (NotchState.open)
                content.forceActiveFocus();
        }
    }

    Item {
        id: backdrop
        width: window.overlayOpen ? parent.width : 0
        height: window.overlayOpen ? parent.height : 0

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
            onPressed: {
                NotchState.open = false;
                PowerState.open = false;
            }
        }
    }

    Item {
        id: band
        width: parent.width
        height: Theme.band

        Shape {
            anchors.fill: parent
            clip: true
            preferredRendererType: Shape.CurveRenderer

            ShapePath {
                fillColor: Qt.rgba(Theme.bar.r, Theme.bar.g, Theme.bar.b, Theme.barOpacity)
                fillRule: ShapePath.OddEvenFill
                strokeWidth: -1

                PathRectangle {
                    width: band.width
                    height: band.height
                }
                PathSvg {
                    path: notch.outline(notch.x)
                }
            }
        }

        WorkspaceDots {
            anchors.left: parent.left
            anchors.leftMargin: Theme.sideMargin
            height: Theme.band
        }

        StatusItems {
            window: window
            anchors.right: parent.right
            anchors.rightMargin: Theme.sideMargin
            height: Theme.band
        }
    }

    NotchShape {
        id: notch
        anchors.horizontalCenter: parent.horizontalCenter
        bodyWidth: content.targetWidth
        bodyHeight: content.targetHeight
        tint: content.expanded ? Theme.glassOpacityOpen : Theme.glassOpacity

        Behavior on tint {
            NumberAnimation {
                duration: 220
                easing.type: Easing.OutCubic
            }
        }

        Behavior on bodyWidth {
            SpringAnimation {
                spring: Theme.spring
                damping: Theme.damping
                epsilon: 0.25
            }
        }

        Behavior on bodyHeight {
            SpringAnimation {
                spring: Theme.spring
                damping: Theme.damping
                epsilon: 0.25
            }
        }

        NotchContent {
            id: content
            x: Theme.flare
            width: notch.bodyWidth
            height: notch.bodyHeight
        }
    }

    Item {
        id: powerMenuMask
        x: powerMenu.x
        y: powerMenu.y
        width: PowerState.open ? powerMenu.width : 0
        height: PowerState.open ? powerMenu.height : 0
    }

    PowerMenu {
        id: powerMenu
        anchors.right: parent.right
        anchors.rightMargin: Theme.sideMargin
        y: PowerState.open ? Theme.band + 8 : Theme.band
    }
}
