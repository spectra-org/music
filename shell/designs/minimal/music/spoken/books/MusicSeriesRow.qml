import QtQuick
import "../../../../../core"
import "../../../../../modules/music"
import "../../../blocks"
import "../../.."
import "../.."
import "../../../../../modules/music/spoken.js" as S

// A book on a series' or a collection's page: its place in the
// series (none in a collection), the cover, the title, the author with
// the reader, then the state line (a bar and the time left, Finished · Oct
// 2026, New, or the length); a play button. Finished ones quiet. A click
// opens the book.
//   item: a book; place: "1", "2.5", "Book 3" or "" (shown "#1", "#2.5",
//   "Book 3"); placeWidth: the place column (the page's
//   widest, so rows line up; 0: none); dpr; opened()
//   arranging: Move up / Move down instead of play
//   (also Alt+Up / Alt+Down); first, last: which of them are off;
//   moved(dir: -1 | 1)
ListRow {
    id: row

    property var item: null
    property string place: ""
    property real placeWidth: place !== "" ? Look.control.sm : 0
    property real dpr: 1
    property bool arranging: false
    property bool first: false
    property bool last: false

    signal opened
    signal moved(int dir)

    readonly property bool done: S.bookState(item) === "played"

    height: MusicLook.mini + Look.space.md
    radius: Look.radiusNormal
    activeFocusOnTab: true
    Accessible.name: item?.title ?? ""
    onClicked: row.opened()
    Keys.onReturnPressed: row.opened()
    Keys.onEnterPressed: row.opened()
    Keys.onUpPressed: event => {
        event.accepted = row.arranging && (event.modifiers & Qt.AltModifier) && !row.first;
        if (event.accepted)
            row.moved(-1);
    }
    Keys.onDownPressed: event => {
        event.accepted = row.arranging && (event.modifiers & Qt.AltModifier) && !row.last;
        if (event.accepted)
            row.moved(1);
    }

    SelectionRing {
        radius: row.radius
        shown: row.activeFocus
    }
    Label {
        id: num
        x: Look.space.sm
        width: row.placeWidth
        anchors.verticalCenter: parent.verticalCenter
        horizontalAlignment: Text.AlignHCenter
        role: "title"
        tabular: true
        color: Theme.onSurfaceVariant
        elide: Text.ElideRight
        text: S.placeText(row.place)
    }
    MusicCover {
        id: cover
        anchors.left: num.right
        anchors.leftMargin: row.placeWidth > 0 ? Look.space.sm : 0
        anchors.verticalCenter: parent.verticalCenter
        width: MusicLook.thumb + Look.space.sm
        height: width
        item: row.item
        dpr: row.dpr
        radius: Look.radiusSmall
        opacity: row.done ? 1 - MusicLook.stackDim : 1
    }
    Column {
        anchors.left: cover.right
        anchors.leftMargin: Look.space.md
        anchors.right: row.arranging ? moves.left : play.left
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.xs / 2

        Label {
            width: parent.width
            role: "bodyStrong"
            color: row.done ? Theme.onSurfaceVariant : row.fg
            elide: Text.ElideRight
            text: row.item?.title ?? ""
        }
        Label {
            visible: text !== ""
            width: parent.width
            role: "bodySmall"
            color: Theme.onSurfaceVariant
            elide: Text.ElideRight
            text: [(row.item?.authors ?? []).join(", "), (row.item?.narrators ?? []).length > 0 ? "read by " + row.item.narrators.join(", ") : ""].filter(x => x !== "").join(" · ")
        }
        MusicTileState {
            width: Math.min(parent.width, MusicLook.panel)
            item: row.item
        }
    }
    Row {
        id: moves
        visible: row.arranging
        anchors.right: parent.right
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.xs

        IconButton {
            size: "sm"
            icon: "arrow_upward"
            accessibleName: "Move up"
            enabled: !row.first
            activeFocusOnTab: false
            onClicked: row.moved(-1)
        }
        IconButton {
            size: "sm"
            icon: "arrow_downward"
            accessibleName: "Move down"
            enabled: !row.last
            activeFocusOnTab: false
            onClicked: row.moved(1)
        }
    }
    IconButton {
        id: play
        visible: !row.arranging
        anchors.right: parent.right
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        size: "sm"
        icon: row.done ? "replay" : "play_arrow"
        accessibleName: row.done ? "Play again" : "Play"
        activeFocusOnTab: false
        onClicked: Music.playSpoken(row.item.id)
    }
}
