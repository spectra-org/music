pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The music app: one content for every place, laid out by its place's
// layout (MusicLayout) and the width it gets. Wide: the edit bar, the
// navigation (sidebar, collapsible to the rail; rail; tabs in the
// header), the page, the right panel or the edit sheet, the player bar.
// Compact (below MusicLook.narrow, or nav "bottom"): a header, the page,
// the mini player, the bottom bar; now playing and the queue sheet slide
// over it. Overlays: MusicOverlays. Not ok (no daemon, off, no account,
// …): MusicStatus. Hidden (sharing): no titles or covers. Keys: the
// keymap (MusicKeys) first, then Esc closes the innermost (menu, options,
// look menu, sheet, now playing, edit mode), goes back, then asks to
// close (closeRequested). The place draws the surface.
//   place:    the layout's place (window, float, drawer, dock, widget)
//   backdrop: the surface colour; shown: the place is open; dpr
//   closeRequested()
FocusScope {
    id: root

    property string place: MusicLayout.current
    property color backdrop: Look.surfaceColor("normal")
    property bool shown: true
    property real dpr: 1

    signal closeRequested

    // Pages load once the place has been opened.
    property bool everShown: false
    Component.onCompleted: everShown = shown

    readonly property var layout: MusicLayout.of(place)
    readonly property bool ok: Music.libraryOk
    readonly property int pad: Look.padding
    readonly property int gap: Look.space.md
    readonly property bool compact: width < MusicLook.narrow || layout.nav === "bottom"
    // The sidebar shows as the rail when collapsed, and when the window is
    // too narrow for it beside the panel.
    readonly property string navStyle: compact ? "bottom" : layout.nav === "sidebar" && (layout.collapsed || width < MusicLook.sidebarMin) ? "rail" : layout.nav

    // --- State (settable, e.g. by the gallery) -------------------------------

    readonly property MusicRouter router: MusicRouter {
        onMoved: {
            root.closeOverlays();
            root.focusPage();
        }
    }
    property bool editing: false
    property bool lookOpen: false
    property string optionsFor: ""
    property point optionsAt: Qt.point(0, 0)
    property var menuTrack: null
    property point menuAt: Qt.point(0, 0)
    // The spoken section whose library menu is open ("" = none).
    property string spaceMenu: ""
    property point spaceMenuAt: Qt.point(0, 0)
    // A book's or an episode's menu: {item, from} (from:
    // "continue", "show" or ""); null = none.
    property var spokenMenu: null
    property point spokenMenuAt: Qt.point(0, 0)
    // Compact: now playing over the page; wide: now playing full screen.
    property bool nowOpen: false
    property string fullTab: layout.tab
    property bool queueOpen: false
    // Compact now playing: the lyrics are open.
    property bool lyricsOpen: false
    readonly property alias keys: keys

    readonly property bool editInPlace: editing && layout.edit === "inplace"
    readonly property bool editSheet: editing && layout.edit === "sheet" && !compact
    readonly property bool showBar: !compact && Music.player !== null && (layout.nowPlaying !== "panel" || !layout.panel)
    readonly property bool showPanel: !compact && !editSheet && layout.panel && layout.nowPlaying !== "bar"
    readonly property bool hasPlayerControls: compact || showBar || (showPanel && layout.nowPlaying === "panel")

    // --- Layout changes ------------------------------------------------------

    function changeLayout(f: var): void {
        MusicLayout.change(place, f);
    }
    function setLayout(key: string, value: var): void {
        MusicLayout.setKey(place, key, value);
    }
    function patchLayout(p: var): void {
        changeLayout(l => Object.assign({}, l, p));
    }
    // Adds a section at the end; a playlist or genre opens its options.
    function addSection(kind: string): string {
        changeLayout(l => MusicLayout.addSection(l, kind, null));
        const s = layout.home[layout.home.length - 1];
        if (s && (kind === "playlist" || kind === "genre") && !editSheet)
            Qt.callLater(() => root.optionsFor = s.id);
        return s?.id ?? "";
    }

    // --- Overlays ------------------------------------------------------------

    function showMenu(track: var, anchor: Item): void {
        const p = anchor.mapToItem(root, anchor.width, anchor.height);
        menuAt = Qt.point(p.x, p.y);
        menuTrack = track;
    }
    function showSpokenMenu(item: var, anchor: Item, from: string): void {
        const p = anchor.mapToItem(root, anchor.width, anchor.height);
        spokenMenuAt = Qt.point(p.x, p.y);
        spokenMenu = {
            item: item,
            from: from
        };
    }
    function showSpaceMenu(media: string, anchor: Item): void {
        const p = anchor.mapToItem(root, 0, anchor.height);
        spaceMenuAt = Qt.point(p.x, p.y);
        spaceMenu = spaceMenu === media ? "" : media;
    }
    function showOptions(id: string, anchor: Item): void {
        if (optionsFor === id) {
            optionsFor = "";
            return;
        }
        const p = anchor.mapToItem(root, 0, anchor.height);
        optionsAt = Qt.point(p.x, p.y);
        optionsFor = id;
    }
    function openFull(tab: string): void {
        fullTab = tab || layout.tab;
        nowOpen = true;
    }
    function closeOverlays(): void {
        menuTrack = null;
        spokenMenu = null;
        spaceMenu = "";
        optionsFor = "";
        lookOpen = false;
        nowOpen = false;
        queueOpen = false;
    }
    function focusPage(): void {
        Qt.callLater(() => {
            if (!pages.focusFirst())
                root.forceActiveFocus();
        });
    }
    // Esc: the innermost first; false when there is nothing left (close).
    function goOut(): bool {
        if (menuTrack !== null)
            menuTrack = null;
        else if (spokenMenu !== null)
            spokenMenu = null;
        else if (spaceMenu !== "")
            spaceMenu = "";
        else if (optionsFor !== "")
            optionsFor = "";
        else if (lookOpen)
            lookOpen = false;
        else if (queueOpen)
            queueOpen = false;
        else if (nowOpen)
            nowOpen = false;
        else if (editing)
            editing = false;
        else if (!router.back())
            return false;
        return true;
    }

    onShownChanged: {
        if (shown) {
            everShown = true;
            focusPage();
        } else {
            menuTrack = null;
            spaceMenu = "";
            spokenMenu = null;
        }
    }
    onEditingChanged: {
        if (!editing)
            optionsFor = "";
    }
    // The keymap first (a chord or the cheat sheet takes Esc), then Esc's
    // chain.
    Keys.onPressed: e => {
        keys.handle(e);
        if (e.accepted || e.key !== Qt.Key_Escape)
            return;
        e.accepted = true;
        if (!root.goOut())
            root.closeRequested();
    }

    // No account yet (a fresh install): the accounts page, which opens on
    // Add account while its list is empty.
    readonly property bool setup: Music.status === "no_account"
    Loader {
        anchors.fill: parent
        anchors.margins: root.pad
        active: root.setup && root.everShown
        visible: active
        sourceComponent: MusicAccountsPage {
            app: root
        }
    }

    MusicStatus {
        anchors.fill: parent
        visible: !root.ok && !root.setup
    }

    // --- Frame ---------------------------------------------------------------

    MusicEditBar {
        id: editBar
        visible: root.ok && root.editInPlace
        x: root.pad
        y: root.pad
        width: root.width - 2 * root.pad
        height: visible ? Look.control.lg : 0
        app: root
    }
    readonly property real areaTop: editBar.visible ? editBar.y + editBar.height + root.gap : root.pad
    readonly property real areaBottom: root.height - root.pad - (bar.visible ? bar.height + root.gap : 0)

    MusicSidebar {
        id: sidebar
        visible: root.ok && root.navStyle === "sidebar"
        x: root.pad
        y: root.areaTop
        height: root.areaBottom - root.areaTop
        app: root
        dpr: root.dpr
    }
    MusicRail {
        id: rail
        visible: root.ok && root.navStyle === "rail"
        x: root.pad
        y: root.areaTop
        height: root.areaBottom - root.areaTop
        app: root
        expandable: root.layout.nav === "sidebar" && root.layout.collapsed
    }
    readonly property real navWidth: sidebar.visible ? sidebar.width + root.gap : rail.visible ? rail.width + root.gap : 0

    // Beside a right panel or sheet the window's own controls (179 WC1)
    // sit in the window's top-right corner, above it, at the header's height.
    WindowControls {
        id: corner
        visible: shown && root.ok && (panel.visible || sheet.visible)
        width: visible ? implicitWidth : 0
        anchors.right: parent.right
        anchors.rightMargin: root.pad
        y: root.areaTop + (header.height - height) / 2
    }
    readonly property real sideTop: root.areaTop + (corner.visible ? header.height + root.gap : 0)

    MusicNowPanel {
        id: panel
        visible: root.ok && root.showPanel
        anchors.right: parent.right
        anchors.rightMargin: root.pad
        y: root.sideTop
        width: MusicLook.panel
        height: root.areaBottom - y
        app: root
        controls: root.layout.nowPlaying === "panel"
        dpr: root.dpr
    }
    MusicEditSheet {
        id: sheet
        visible: root.ok && root.editSheet
        anchors.right: parent.right
        anchors.rightMargin: root.pad
        y: root.sideTop
        height: root.areaBottom - y
        app: root
    }
    readonly property real sideWidth: panel.visible ? panel.width + root.gap : sheet.visible ? sheet.width + root.gap : 0

    MusicNowBar {
        id: bar
        visible: root.ok && root.showBar
        x: root.pad
        y: root.height - root.pad - height
        width: root.width - 2 * root.pad
        app: root
        dpr: root.dpr
    }

    // --- Content -------------------------------------------------------------

    Item {
        id: content
        visible: root.ok
        x: root.pad + root.navWidth
        y: root.areaTop
        width: root.width - x - root.pad - root.sideWidth
        height: (root.compact ? compactFoot.y - root.gap : root.areaBottom) - y

        MusicHeader {
            id: header
            width: parent.width
            app: root
            compact: root.compact
        }
        MusicPageHost {
            id: pages
            anchors.top: header.bottom
            anchors.topMargin: root.gap
            anchors.bottom: parent.bottom
            width: parent.width
            app: root
            active: root.ok && root.everShown
            dpr: root.dpr
        }
    }

    // --- Compact: mini player and bottom bar ---------------------------------

    Column {
        id: compactFoot
        visible: root.ok && root.compact
        x: root.pad
        y: root.height - root.pad / 2 - height
        width: root.width - 2 * root.pad
        spacing: Look.space.sm

        MusicMiniPlayer {
            visible: Music.player !== null
            width: parent.width
            dpr: root.dpr
            onNowRequested: root.nowOpen = true
            onQueueRequested: root.queueOpen = true
        }
        MusicBottomBar {
            width: parent.width
            app: root
        }
    }

    MusicOverlays {
        anchors.fill: parent
        app: root
        panelArea: panel.visible ? Qt.rect(panel.x, panel.y, panel.width, panel.height) : bar.visible ? Qt.rect(bar.x, bar.y, bar.width, bar.height) : Qt.rect(0, 0, 0, 0)
        lookAt: Qt.point(content.x + content.width, content.y + header.height + Look.space.xs)
    }
    MusicKeys {
        id: keys
        anchors.fill: parent
        app: root
        pageHost: pages
        nowPanel: panel
        nowBar: bar
    }
}
