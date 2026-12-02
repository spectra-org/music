import QtQuick
import "../../../../modules/music"

// Where the music app is: a stack of pages, the last one shown.
// A page: {view, sort, id, name, crumb, query}; views are the pages
// (home, albums, artists, songs, playlists, genres, search, queue, now,
// lyrics, library) and the item pages (album, artist, playlist, genre).
// tab() starts a new stack, go() pushes, back() pops (forward() pushes
// it again; tab and go drop what is ahead); `moved` fires on every
// change (the app closes its overlays and focuses the page).
QtObject {
    id: root

    property var stack: [
        {
            view: "home"
        }
    ]
    readonly property var page: stack[stack.length - 1] ?? {
        view: "home"
    }
    readonly property string tabView: stack[0]?.view ?? "home"
    readonly property bool canBack: stack.length > 1
    // Pages back() left, the last one first.
    property var ahead: []
    readonly property bool canForward: ahead.length > 0

    signal moved

    function tab(view: string, extra: var): void {
        ahead = [];
        stack = [Object.assign({
                view: view
            }, extra ?? {})];
        moved();
    }
    function go(p: var): void {
        ahead = [];
        stack = stack.concat([p]);
        moved();
    }
    function back(): bool {
        if (stack.length <= 1)
            return false;
        ahead = ahead.concat([page]);
        stack = stack.slice(0, -1);
        moved();
        return true;
    }
    function forward(): bool {
        if (ahead.length === 0)
            return false;
        stack = stack.concat([ahead[ahead.length - 1]]);
        ahead = ahead.slice(0, -1);
        moved();
        return true;
    }
    // Changes the shown page in place (a sort, a typed query): back
    // returns to the same state.
    function patch(fields: var): void {
        const next = stack.slice();
        next[next.length - 1] = Object.assign({}, page, fields);
        stack = next;
    }
    // The line a page shows to go back to this one.
    function crumbOf(p: var): string {
        if (p.view === "albums")
            return "Albums · " + (Music.sorts.find(s => s.key === (p.sort ?? "newest"))?.text ?? "");
        if (p.view === "books" && (p.author || p.series || p.collection))
            return p.name ?? "";
        return MusicLayout.pageInfo[p.view]?.text ?? p.name ?? "";
    }
    function openItem(item: var): void {
        if (item?.kind === "episode") {
            // An episode opens its show.
            go({
                view: "show",
                id: item.show_id,
                name: item.show ?? "",
                crumb: crumbOf(page)
            });
            return;
        }
        // An author, a series or a collection: its page.
        if (["author", "series", "collection"].includes(item?.kind ?? "")) {
            openGroup(item.kind, item.name ?? "", item.id ?? "");
            return;
        }
        if (!item || !["album", "artist", "playlist", "genre", "book", "show"].includes(item.kind))
            return;
        go({
            view: item.kind,
            id: item.id,
            name: item.name ?? item.title ?? "",
            crumb: crumbOf(page)
        });
    }
    // A book author's, a series' or a collection's books (`id`: the
    // group's, when known; by name otherwise).
    function openBooks(by: string, name: string, id: string): void {
        const p = {
            view: "books",
            name: name,
            crumb: crumbOf(page)
        };
        p[by] = name;
        if (id)
            p.group = id;
        // Within a library picked in the sidebar.
        if (page.library)
            p.library = page.library;
        go(p);
    }
    // An author's, a series' or a collection's page (by `id` when known,
    // else by name).
    function openGroup(kind: string, name: string, id: string): void {
        const p = {
            view: kind,
            id: id,
            name: name,
            crumb: crumbOf(page)
        };
        if (page.library)
            p.library = page.library;
        go(p);
    }
    function openArtist(id: string): void {
        go({
            view: "artist",
            id: id,
            name: "",
            crumb: crumbOf(page)
        });
    }
    function openAlbum(id: string): void {
        go({
            view: "album",
            id: id,
            name: "",
            crumb: crumbOf(page)
        });
    }
    function playItem(item: var): void {
        if (["book", "episode"].includes(item?.kind ?? ""))
            Music.playSpoken(item.id);
        else
            Music.playWhole(item?.kind ?? "", item?.id ?? "", false);
    }
}
