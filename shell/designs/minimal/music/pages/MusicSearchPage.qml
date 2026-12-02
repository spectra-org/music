pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// Search in the music library: the field (typing searches after a
// short pause; Enter at once, Down to the results), then the results
// grouped: artists (rows), albums (a shelf of covers), tracks (rows; Enter
// plays the found tracks from there). An empty field shows the recent
// searches; a search is remembered on Enter or when a result is
// opened or played.
//   query: the typed text
//   dpr:   device pixel ratio
//   opened(item), played(item), menuRequested(track, anchor)
Item {
    id: root

    property alias query: field.text
    property real dpr: 1

    signal opened(var item)
    signal played(var item)
    onOpened: remember()
    onPlayed: remember()
    signal menuRequested(var track, Item anchor)

    property var results: []
    property string asked: ""
    property bool searching: false
    property string error: ""
    readonly property var artists: results.filter(i => i.kind === "artist")
    readonly property var albums: results.filter(i => i.kind === "album")
    readonly property var tracks: results.filter(i => i.kind === "track")
    readonly property string currentId: Music.track?.id ?? ""

    function search(): void {
        const q = query.trim();
        if (q === "" || q === asked)
            return;
        asked = q;
        searching = true;
        Music.list("search", {
            query: q
        }, r => {
            if (!root || q !== root.asked)
                return;
            root.searching = false;
            root.error = r.ok ? "" : (r.error ?? "server");
            root.results = r.ok ? (r.items ?? []) : [];
        });
    }
    function remember(): void {
        MusicSearchHistory.add(query);
    }
    function rerun(q: string): void {
        query = q;
        pause.stop();
        search();
        remember();
    }
    function focusFirst(): void {
        field.forceActiveFocus();
    }
    onQueryChanged: {
        if (query.trim() === "") {
            asked = "";
            results = [];
            pause.stop();
        } else
            pause.restart();
    }
    Component.onCompleted: {
        if (query.trim() !== "")
            search();
    }

    Timer {
        id: pause
        interval: 300
        onTriggered: root.search()
    }

    Field {
        id: field
        width: parent.width
        icon: "search"
        placeholder: "Artists, albums, tracks"
        hint: root.searching ? "…" : ""
        onAccepted: {
            pause.stop();
            root.search();
            root.remember();
        }
        onKeyPressed: e => {
            if (e.key === Qt.Key_Down && root.query.trim() === "") {
                recent.focusFirst();
                e.accepted = true;
            } else if (e.key === Qt.Key_Down) {
                const n = field.input.nextItemInFocusChain(true);
                if (n && n !== field.input)
                    n.forceActiveFocus();
                e.accepted = true;
            }
        }
    }

    component Heading: Label {
        topPadding: Look.space.sm
        role: "title"
    }

    MusicSearchRecent {
        id: recent
        anchors.top: field.bottom
        anchors.topMargin: Look.space.md
        width: parent.width
        visible: root.query.trim() === "" && items.length > 0
        onPicked: q => root.rerun(q)
    }

    Flickable {
        id: flick
        visible: root.query.trim() !== ""
        anchors.top: field.bottom
        anchors.topMargin: Look.space.md
        anchors.bottom: parent.bottom
        width: parent.width
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        contentHeight: col.implicitHeight
        contentWidth: width

        WheelScroll {
            view: flick
        }

        Column {
            id: col
            width: flick.width
            spacing: Look.space.sm

            Heading {
                visible: root.artists.length > 0
                text: "Artists"
            }
            Repeater {
                model: root.artists.slice(0, 6)

                MusicItemRow {
                    required property var modelData
                    width: col.width
                    item: modelData
                    dpr: root.dpr
                    onOpened: root.opened(modelData)
                }
            }

            Heading {
                visible: root.albums.length > 0
                text: "Albums"
            }
            ListView {
                id: albumShelf
                visible: root.albums.length > 0
                width: col.width
                height: visible ? (currentItem?.height ?? MusicLook.shelfCover.m + Look.space.xxl + Look.space.lg) : 0
                orientation: ListView.Horizontal
                spacing: Look.space.md
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                activeFocusOnTab: true
                model: root.albums
                Keys.onReturnPressed: root.opened(root.albums[currentIndex])
                Keys.onEnterPressed: root.opened(root.albums[currentIndex])
                // The selection shows while the keyboard is used.
                Keys.onPressed: event => {
                    Music.keyNav = true;
                    event.accepted = false;
                }
                onMovementStarted: Music.keyNav = false

                WheelScroll {
                    view: albumShelf
                    sideways: true
                    onScrolled: Music.keyNav = false
                }

                delegate: MusicTile {
                    required property var modelData
                    required property int index
                    item: modelData
                    size: MusicLook.shelfCover.m
                    dpr: root.dpr
                    selected: albumShelf.activeFocus && albumShelf.currentIndex === index
                    onOpened: root.opened(modelData)
                    onPlayed: root.played(modelData)
                }
            }

            Heading {
                visible: root.tracks.length > 0
                text: "Tracks"
            }
            Repeater {
                model: root.tracks

                MusicTrackRow {
                    required property var modelData
                    required property int index
                    width: col.width
                    track: modelData
                    thumb: true
                    showArtist: true
                    current: Music.sameId(modelData.id, root.currentId)
                    dpr: root.dpr
                    onActivated: {
                        root.remember();
                        Music.play(root.tracks.map(t => t.id), index);
                    }
                    onPlayNextRequested: Music.queueAdd([modelData.id], true)
                    onQueueRequested: Music.queueAdd([modelData.id], false)
                    onMenuRequested: anchor => root.menuRequested(modelData, anchor)
                    onActiveFocusChanged: if (activeFocus) {
                        const p = mapToItem(col, 0, 0);
                        if (p.y < flick.contentY)
                            flick.contentY = p.y;
                        else if (p.y + height > flick.contentY + flick.height)
                            flick.contentY = p.y + height - flick.height;
                    }
                }
            }
        }
    }

    Label {
        anchors.top: field.bottom
        anchors.topMargin: Look.space.xl
        anchors.horizontalCenter: parent.horizontalCenter
        visible: !root.searching && root.asked !== "" && root.results.length === 0
        role: "body"
        color: Theme.onSurfaceVariant
        text: root.error !== "" ? Music.errorText(root.error) : "Nothing found"
    }
}
