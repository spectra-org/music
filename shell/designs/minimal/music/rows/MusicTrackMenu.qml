pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// A track's menu in the music app: play next, add to queue, an
// instant mix, star, go to artist, go to album (not on the album's
// own page). Fills the app; a click outside closes it. Keys: Up/Down, Enter, Esc.
//   app:   the MusicApp (menuTrack, menuAt, router)
Item {
    id: root

    property var app: null
    readonly property var track: app?.menuTrack ?? null

    visible: track !== null

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: root.app.menuTrack = null
    }
    CalendarMenu {
        id: menu
        readonly property bool starred: Music.isStarred(root.track)
        readonly property int pad: Look.padding
        x: Math.max(pad, Math.min(root.width - width - pad, (root.app?.menuAt.x ?? 0) - width))
        y: (root.app?.menuAt.y ?? 0) + height > root.height - pad ? Math.max(pad, (root.app?.menuAt.y ?? 0) - height - Look.control.sm) : (root.app?.menuAt.y ?? 0)
        width: MusicLook.menuWidth
        items: root.track === null ? [] : [
            {
                key: "next",
                text: "Play next",
                icon: "playlist_play"
            },
            {
                key: "queue",
                text: "Add to queue",
                icon: "playlist_add"
            },
            {
                key: "mix",
                text: "Instant mix",
                icon: "radio"
            },
            {
                key: "star",
                text: starred ? "Unstar" : "Star",
                icon: "star"
            },
            {
                key: "artist",
                text: "Go to artist",
                icon: "person"
            }
        ].concat(root.app?.router.page.view === "album" ? [] : [
            {
                key: "album",
                text: "Go to album",
                icon: "album"
            }
        ])
        onPicked: key => {
            const t = root.track;
            root.app.menuTrack = null;
            if (!t)
                return;
            if (key === "next")
                Music.queueAdd([t.id], true);
            else if (key === "queue")
                Music.queueAdd([t.id], false);
            else if (key === "mix")
                Music.mix("track", t.id);
            else if (key === "star")
                Music.star(t.id, !starred, "track");
            else if (key === "artist" && t.artist_id)
                root.app.router.openArtist(t.artist_id);
            else if (key === "album" && t.album_id)
                root.app.router.openAlbum(t.album_id);
        }
        onVisibleChanged: {
            if (visible) {
                current = 0;
                forceActiveFocus();
            }
        }
        Keys.onEscapePressed: root.app.menuTrack = null
    }
}
