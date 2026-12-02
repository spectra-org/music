pragma ComponentBehavior: Bound

import QtQuick
import "../../../../../core"
import "../../../blocks"
import "../../.."
import "../.."

// A list page's sort menu, opened by its MusicSortChip under
// the chip. Picking the shown sort again reverses it. Fill the page with
// it (declare it last); a click outside or Esc closes.
//   options: [{key, text}]; sort; desc; toggle(anchor); picked(key, desc)
Item {
    id: root

    property var options: []
    property string sort: ""
    property bool desc: false
    property bool open: false
    property point at: Qt.point(0, 0)

    signal picked(string key, bool desc)

    function toggle(anchor: Item): void {
        const p = anchor.mapToItem(root, anchor.width, anchor.height + Look.space.xs);
        at = Qt.point(p.x - MusicLook.menuWidth, p.y);
        open = !open;
        if (open)
            Qt.callLater(() => {
                menu.current = Math.max(0, root.options.findIndex(o => o.key === root.sort));
                menu.forceActiveFocus();
            });
    }

    visible: open
    z: 10

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: root.open = false
    }
    CalendarMenu {
        id: menu
        x: Math.max(0, root.at.x)
        y: root.at.y
        width: MusicLook.menuWidth
        items: root.options.map(o => ({
                    key: o.key,
                    text: o.text,
                    icon: o.key === root.sort ? (root.desc ? "arrow_upward" : "arrow_downward") : "",
                    checked: o.key === root.sort
                }))
        onPicked: key => {
            root.open = false;
            root.picked(key, key === root.sort ? !root.desc : false);
        }
        Keys.onEscapePressed: root.open = false
    }
}
