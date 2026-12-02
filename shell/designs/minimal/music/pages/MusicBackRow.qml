import QtQuick
import "../../../../core"
import "../../blocks"
import "../.."
import ".."

// A page's top row: Back, then where it came from (`crumb`). Anything
// added sits at the right end (`crumbRight`: where the crumb stops).
//   back(): Back was clicked
Item {
    id: row

    property string crumb: ""
    property real crumbRight: 0

    signal back

    width: parent.width
    height: Look.control.lg

    IconButton {
        id: backButton
        anchors.verticalCenter: parent.verticalCenter
        size: MusicLook.headerSize
        icon: "arrow_back"
        accessibleName: "Back"
        onClicked: row.back()
    }
    Label {
        anchors.left: backButton.right
        anchors.leftMargin: Look.space.sm
        anchors.right: parent.right
        anchors.rightMargin: row.crumbRight
        anchors.verticalCenter: parent.verticalCenter
        role: "body"
        color: Theme.onSurfaceVariant
        elide: Text.ElideRight
        text: row.crumb
    }
}
