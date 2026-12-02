pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// Home: the layout's sections top to bottom (Symfonium), scrolling.
// Editing in place: every section framed with its controls, dragged
// by its handle (a line shows where it lands), "+ Add section" at the end.
// Nothing at all: the empty state.
//   app: the MusicApp
Item {
    id: root

    property var app: null
    property real dpr: 1

    readonly property var sections: app?.layout.home ?? []
    readonly property bool editing: app?.editing === true && app?.layout.edit === "inplace"
    property int dragFrom: -1
    property int dragTo: -1

    function focusFirst(): void {
        flick.forceActiveFocus();
    }
    // The section under y (in the column), by their middles.
    function slotAt(y: real): int {
        let i = 0;
        for (; i < sections.length; i++) {
            const it = rep.itemAt(i);
            if (it && y < it.y + it.height / 2)
                break;
        }
        return Math.max(0, Math.min(sections.length - 1, i));
    }

    MusicStatus {
        anchors.fill: parent
        visible: root.sections.length === 0 && !root.editing
        status: "empty"
    }

    Flickable {
        id: flick
        anchors.fill: parent
        clip: true
        contentWidth: width
        contentHeight: col.height + Look.space.lg
        boundsBehavior: Flickable.StopAtBounds
        interactive: root.dragFrom < 0
        onMovementStarted: Music.keyNav = false

        WheelScroll {
            view: flick
            onScrolled: Music.keyNav = false
        }

        Column {
            id: col
            width: flick.width
            spacing: root.editing ? Look.space.md : Look.space.xl

            Repeater {
                id: rep
                model: root.sections

                MusicSection {
                    id: sec
                    required property var modelData
                    required property int index
                    width: col.width
                    app: root.app
                    section: modelData
                    editing: root.editing
                    dpr: root.dpr
                    opacity: root.dragFrom === index ? Look.stateLayer.disabled : 1

                    Connections {
                        target: sec.handleArea
                        function onPressed() {
                            root.dragFrom = sec.index;
                            root.dragTo = sec.index;
                        }
                        function onPositionChanged(m) {
                            if (root.dragFrom >= 0)
                                root.dragTo = root.slotAt(sec.handleArea.mapToItem(col, m.x, m.y).y);
                        }
                        function onReleased() {
                            const from = root.dragFrom, to = root.dragTo;
                            root.dragFrom = -1;
                            root.dragTo = -1;
                            if (from >= 0 && to >= 0 && from !== to)
                                root.app.changeLayout(l => MusicLayout.moveSection(l, from, to));
                        }
                    }
                }
            }

            MusicAddSection {
                visible: root.editing
                width: col.width
                onPicked: kind => root.app.addSection(kind)
            }
        }

        // Where the dragged section lands.
        Rectangle {
            readonly property var target: rep.itemAt(root.dragTo)
            visible: root.dragFrom >= 0 && root.dragTo !== root.dragFrom && target !== null
            y: target ? (root.dragTo > root.dragFrom ? target.y + target.height + col.spacing / 2 : target.y - col.spacing / 2) - height / 2 : 0
            width: col.width
            height: Look.stroke.ring
            radius: height / 2
            color: Theme.primary
        }
    }
}
