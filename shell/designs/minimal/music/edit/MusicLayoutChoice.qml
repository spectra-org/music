import QtQuick
import ".."
import "choices.js" as Choices

// One layout choice of the look menu and the edit sheet (choices.js): its
// value from the place's layout, a pick saved there. Set the width.
//   app: the MusicApp; layoutKey: the layout key
MusicChoiceRow {
    id: root

    property var app: null
    property string layoutKey: ""
    readonly property var choice: Choices.layout[layoutKey] ?? {}

    text: choice.text ?? ""
    options: choice.options ?? []
    value: (app?.layout ?? {})[layoutKey]
    onPicked: k => {
        const p = {};
        p[root.layoutKey] = k;
        if (root.choice.also)
            root.app.patchLayout(Object.assign(p, root.choice.also));
        else
            root.app.setLayout(root.layoutKey, k);
    }
}
