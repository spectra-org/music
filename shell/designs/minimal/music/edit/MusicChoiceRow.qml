import QtQuick
import "../../../../core"
import "../../blocks"
import "../.."

// A labelled choice (the look menu and section options): a caption over
// a segmented switch. Set the width.
//   text:    the caption
//   options: [{key, text, icon}] or [key, text] pairs
//   value:   the picked key
//   picked(key)
Column {
    id: root

    property string text: ""
    property var options: []
    property var value: ""

    readonly property var items: options.map(o => Array.isArray(o) ? {
            key: o[0],
            text: o[1]
        } : o)

    signal picked(var key)

    spacing: Look.space.xs

    Label {
        visible: root.text !== ""
        role: "label"
        color: Theme.onSurfaceVariant
        text: root.text
    }
    Segmented {
        width: parent.width
        equal: true
        track: Theme.surfaceContainer
        interactive: true
        options: root.items.map(o => ({
                    icon: o.icon ?? "",
                    text: o.text
                }))
        current: root.items.findIndex(o => o.key === root.value)
        onPicked: i => root.picked(root.items[i].key)
    }
}
