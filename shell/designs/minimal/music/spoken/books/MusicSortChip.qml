import QtQuick
import "../../../../../core"
import "../../../blocks"
import "../../.."

// The sort chip at the right of a chips row: "swap_vert Recently
// added" (an up arrow while reversed); a click opens `menu` under it.
//   menu: the page's MusicSortMenu
Chip {
    id: root

    property var menu: null

    kind: "surface"
    icon: root.menu?.desc ? "arrow_upward" : "swap_vert"
    text: root.menu?.options.find(o => o.key === root.menu.sort)?.text ?? ""

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: root.menu.toggle(root)
    }
}
