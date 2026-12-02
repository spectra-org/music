.pragma library

// The music app's layout: pure functions over a plain object, one
// per place (window, float, drawer, dock, widget). MusicLayout keeps them
// and saves them; the design reads them. Every value is checked here, so a
// hand-edited layout.json can't break the app.
//
// A layout:
//   nav:        sidebar | rail | tabs | bottom
//   collapsed:  the sidebar shrunk to the rail
//   playlistSort: the sidebar's playlists: server (the server's order) | alpha
//   nowPlaying: panel | bar | bar+panel
//   panel:      the right panel is open (hidden: the bar instead)
//   tab:        the panel's tab: queue | lyrics
//   edit:       inplace | sheet
//   librarySwitch: header (a menu on a spoken section header) | switch
//   discs:      headers (a header per disc) | compact ("1-01"), on albums
//               with two or more discs
//   lyrics:     cover | full | strip
//   panelHead:  none | title (the right panel's "Now playing" and close)
//   spokenPanel: chapters | chapters+queue (beside a book or an episode)
//   pages:      [{id, shown}] every page, in navigation order
//   opts:       {page: {look, size, sort, fields}} per-page options
//   home:       [section] Home's sections, top to bottom
//   slots:      the bottom nav's five slots
//   folded:     sidebar sections folded: podcast | audiobook | playlists
//   space:      {media: library id} the library a spoken section shows;
//               "" or missing: the merged one

const navs = ["sidebar", "rail", "tabs", "bottom"];
const nows = ["panel", "bar", "bar+panel"];
const edits = ["inplace", "sheet"];
const lyricLooks = ["cover", "full", "strip"];
const kinds = ["recent", "newest", "frequent", "starred", "random", "playlist", "genre", "top_artists", "recent_songs", "top_songs", "continue_books", "continue_episodes"];
// Continue listening: a section per spoken kind, shown
// only while some account serves it; put on top of Home once (`spoken`).
const spokenKinds = ["continue_books", "continue_episodes"];
const looks = ["shelf", "grid", "list", "playlist-hero"];
const sizes = ["s", "m", "l"];
const pageIds = ["home", "albums", "artists", "songs", "playlists", "genres", "search", "queue", "now", "lyrics"];
// In the navigation by default; queue, now playing and lyrics open from
// the player.
const shownPages = ["home", "albums", "artists", "songs", "playlists", "genres", "search"];
const slotIds = ["home", "library", "search", "playlists", "queue"];

const pageInfo = {
    home: {
        icon: "home",
        text: "Home"
    },
    albums: {
        icon: "album",
        text: "Albums"
    },
    artists: {
        icon: "person",
        text: "Artists"
    },
    songs: {
        icon: "music_note",
        text: "Songs"
    },
    playlists: {
        icon: "queue_music",
        text: "Playlists"
    },
    genres: {
        icon: "category",
        text: "Genres"
    },
    search: {
        icon: "search",
        text: "Search"
    },
    queue: {
        icon: "playlist_play",
        text: "Queue"
    },
    now: {
        icon: "play_circle",
        text: "Now playing"
    },
    lyrics: {
        icon: "lyrics",
        text: "Lyrics"
    },
    library: {
        icon: "library_music",
        text: "Library"
    },
    // The sidebar's Podcasts and Audiobooks groups.
    shows: {
        icon: "podcasts",
        text: "Shows"
    },
    episodes: {
        icon: "new_releases",
        text: "Latest episodes"
    },
    books: {
        icon: "auto_stories",
        text: "Library"
    },
    book_authors: {
        icon: "history_edu",
        text: "Authors"
    },
    book_series: {
        icon: "collections_bookmark",
        text: "Series"
    },
    // Audiobookshelf collections and playlists; shown while any pass.
    book_collections: {
        icon: "collections",
        text: "Collections"
    },
    // The accounts manager, pinned to the sidebar's foot.
    accounts: {
        icon: "manage_accounts",
        text: "Accounts"
    }
};
// The sidebar's groups per spoken kind.
const spokenGroups = [
    {
        media: "podcast",
        text: "Podcasts",
        pages: ["shows", "episodes"]
    },
    {
        media: "audiobook",
        text: "Audiobooks",
        pages: ["books", "book_authors", "book_series", "book_collections"]
    }
];

// Per-page options: defaults, and which fields and sorts each page has.
const pageDefaults = {
    albums: {
        look: "grid",
        size: "m",
        sort: "newest",
        fields: ["artist", "year"]
    },
    artists: {
        look: "grid",
        size: "m",
        sort: "alpha",
        fields: ["albums"]
    },
    songs: {
        look: "list",
        size: "m",
        sort: "alpha",
        fields: ["artist", "album", "duration"]
    },
    playlists: {
        look: "grid",
        size: "m",
        sort: "alpha",
        fields: ["songs"]
    },
    genres: {
        look: "list",
        size: "m",
        sort: "alpha",
        fields: ["albums"]
    }
};
const pageFields = {
    albums: ["artist", "year"],
    artists: ["albums"],
    songs: ["artist", "album", "duration"],
    playlists: ["songs", "owner"],
    genres: ["albums", "songs"]
};
const fieldText = {
    artist: "Artist",
    year: "Year",
    albums: "Albums",
    album: "Album",
    duration: "Length",
    songs: "Songs",
    owner: "Owner"
};

// Section kinds that list tracks (their looks are list or playlist-hero).
const trackKinds = ["playlist", "recent_songs", "top_songs"];

function pick(v, list, d) {
    return list.includes(v) ? v : d;
}

let seq = 0;
function newId() {
    return "s" + Date.now().toString(36) + (seq++).toString(36);
}

// A Home section: kind (a source above), look, size (s|m|l), rows (shelf
// and grid), count (items), title ("" = the kind's), all (the "All"
// button), source (a playlist or genre id) and sourceName.
function section(kind, extra) {
    const tracks = trackKinds.includes(kind) || kind === "continue_episodes";
    const s = {
        id: newId(),
        kind: pick(kind, kinds, "recent"),
        look: kind === "playlist" ? "playlist-hero" : tracks ? "list" : "shelf",
        size: "m",
        rows: 1,
        count: tracks ? 6 : 20,
        title: "",
        all: true,
        source: "",
        sourceName: ""
    };
    return Object.assign(s, extra ?? {});
}

function cleanSection(s) {
    if (!s || typeof s !== "object" || !kinds.includes(s.kind))
        return null;
    const d = section(s.kind, {
        id: typeof s.id === "string" && s.id !== "" ? s.id : newId()
    });
    return {
        id: d.id,
        kind: s.kind,
        look: pick(s.look, looks, d.look),
        size: pick(s.size, sizes, "m"),
        rows: [1, 2, 3].includes(s.rows) ? s.rows : 1,
        count: Number.isInteger(s.count) && s.count > 0 && s.count <= 60 ? s.count : d.count,
        title: typeof s.title === "string" ? s.title.slice(0, 80) : "",
        all: s.all !== false,
        source: typeof s.source === "string" ? s.source : "",
        sourceName: typeof s.sourceName === "string" ? s.sourceName : ""
    };
}

// Home from the config: [music.layout] home sections when set, else the
// older `[music] home` shelves in the `home_look`.
function homeFrom(c) {
    if (Array.isArray(c.sections) && c.sections.length > 0)
        return c.sections.map((s, i) => cleanSection(Object.assign({
                id: "c" + i
            }, s))).filter(s => s !== null);
    const look = c.homeLook === "grid" ? "grid" : "shelf";
    return (c.home ?? ["recent", "newest", "starred", "random"]).filter(k => kinds.includes(k)).map((k, i) => section(k, {
            id: "d" + i,
            look: trackKinds.includes(k) ? "list" : look
        }));
}

function pagesFrom(list) {
    const shown = list.filter((p, i) => pageIds.includes(p) && list.indexOf(p) === i);
    return shown.map(id => ({
                id: id,
                shown: true
            })).concat(pageIds.filter(id => !shown.includes(id)).map(id => ({
                id: id,
                shown: false
            })));
}

// The starting point: the config (`cfg`: nav, nowPlaying, edit, lyrics,
// pages, sections, home, homeLook; any may be missing).
function defaults(cfg) {
    const c = cfg ?? {};
    return {
        nav: pick(c.nav, navs, "sidebar"),
        collapsed: false,
        playlistSort: "server",
        nowPlaying: pick(c.nowPlaying, nows, "panel"),
        panel: true,
        tab: "queue",
        edit: pick(c.edit, edits, "inplace"),
        librarySwitch: pick(c.librarySwitch, ["header", "switch"], "header"),
        discs: pick(c.discs, ["headers", "compact"], "headers"),
        panelHead: pick(c.panelHead, ["none", "title"], "none"),
        spokenPanel: pick(c.spokenPanel, ["chapters", "chapters+queue"], "chapters"),
        spoken: false,
        lyrics: pick(c.lyrics, lyricLooks, "cover"),
        pages: pagesFrom(Array.isArray(c.pages) ? c.pages : shownPages),
        opts: {},
        home: homeFrom(c),
        slots: slotIds.slice(),
        folded: [],
        space: {}
    };
}

// A saved layout over the defaults, every value checked.
function normalize(l, cfg) {
    const out = defaults(cfg);
    if (!l || typeof l !== "object")
        return withSpoken(out);
    out.nav = pick(l.nav, navs, out.nav);
    out.collapsed = l.collapsed === true;
    out.playlistSort = pick(l.playlistSort, ["server", "alpha"], out.playlistSort);
    out.nowPlaying = pick(l.nowPlaying, nows, out.nowPlaying);
    out.panel = l.panel !== false;
    out.tab = pick(l.tab, ["queue", "lyrics", "chapters"], out.tab);
    out.edit = pick(l.edit, edits, out.edit);
    out.librarySwitch = pick(l.librarySwitch, ["header", "switch"], out.librarySwitch);
    out.discs = pick(l.discs, ["headers", "compact"], out.discs);
    out.panelHead = pick(l.panelHead, ["none", "title"], out.panelHead);
    out.spokenPanel = pick(l.spokenPanel, ["chapters", "chapters+queue"], out.spokenPanel);
    out.lyrics = pick(l.lyrics, lyricLooks, out.lyrics);
    if (Array.isArray(l.pages)) {
        const seen = [];
        const p = [];
        for (const e of l.pages) {
            if (e && pageIds.includes(e.id) && !seen.includes(e.id)) {
                seen.push(e.id);
                p.push({
                    id: e.id,
                    shown: e.shown !== false
                });
            }
        }
        for (const id of pageIds) {
            if (!seen.includes(id))
                p.push({
                    id: id,
                    shown: false
                });
        }
        out.pages = p;
    }
    if (l.opts && typeof l.opts === "object" && !Array.isArray(l.opts))
        out.opts = l.opts;
    if (Array.isArray(l.home))
        out.home = l.home.map(cleanSection).filter(s => s !== null);
    out.spoken = l.spoken === true;
    if (Array.isArray(l.folded))
        out.folded = l.folded.filter(f => ["podcast", "audiobook", "playlists"].includes(f));
    if (l.space && typeof l.space === "object" && !Array.isArray(l.space)) {
        for (const m of ["podcast", "audiobook"]) {
            if (typeof l.space[m] === "string" && l.space[m].length <= 256)
                out.space[m] = l.space[m];
        }
    }
    if (Array.isArray(l.slots) && l.slots.length === 5 && l.slots.every(s => slotIds.concat(pageIds).includes(s)))
        out.slots = l.slots.slice();
    return withSpoken(out);
}

// Continue listening on top of Home, once: a layout that
// never had them gets both (fixed ids, so it stays the same each time);
// after that (`spoken`) removing them sticks.
function withSpoken(l) {
    if (l.spoken || l.home.some(s => spokenKinds.includes(s.kind)))
        return Object.assign({}, l, {
            spoken: true
        });
    const add = [section("continue_books", {
            id: "continue_books",
            count: 12
        }), section("continue_episodes", {
            id: "continue_episodes",
            count: 5
        })];
    return Object.assign({}, l, {
        spoken: true,
        home: add.concat(l.home)
    });
}

function pageOpts(l, page) {
    return Object.assign({}, pageDefaults[page] ?? {
        look: "list",
        size: "m",
        sort: "alpha",
        fields: []
    }, l?.opts?.[page] ?? {});
}

// --- Changes (each returns a new layout) -------------------------------------

function with_(l, patch) {
    return Object.assign({}, l, patch);
}
function moved(list, from, to) {
    const a = list.slice();
    if (from < 0 || from >= a.length || to < 0 || to >= a.length || from === to)
        return a;
    const [x] = a.splice(from, 1);
    a.splice(to, 0, x);
    return a;
}
function moveSection(l, from, to) {
    return with_(l, {
        home: moved(l.home, from, to)
    });
}
function removeSection(l, id) {
    return with_(l, {
        home: l.home.filter(s => s.id !== id)
    });
}
function addSection(l, kind, extra) {
    return with_(l, {
        home: l.home.concat([section(kind, extra)])
    });
}
function patchSection(l, id, patch) {
    return with_(l, {
        home: l.home.map(s => s.id === id ? cleanSection(Object.assign({}, s, patch)) ?? s : s)
    });
}
function movePage(l, from, to) {
    return with_(l, {
        pages: moved(l.pages, from, to)
    });
}
function togglePage(l, id) {
    return with_(l, {
        pages: l.pages.map(p => p.id === id ? {
                id: p.id,
                shown: !p.shown
            } : p)
    });
}
function setPageOpt(l, page, key, value) {
    const opts = Object.assign({}, l.opts ?? {});
    opts[page] = Object.assign({}, opts[page] ?? {}, {
        [key]: value
    });
    return with_(l, {
        opts: opts
    });
}
// Home's look switch: every album section a shelf or a grid.
function setHomeLook(l, look) {
    return with_(l, {
        home: l.home.map(s => trackKinds.includes(s.kind) || s.kind === "top_artists" ? s : Object.assign({}, s, {
                look: look
            }))
    });
}

// --- Config lines ---------------------------------------------------------

function q(s) {
    return JSON.stringify(String(s));
}
// The layout as `[music.layout]` / `[music.lyrics]` TOML, for the config.
function toToml(l) {
    const lines = ["[music.layout]", "nav = " + q(l.nav), "now_playing = " + q(l.nowPlaying), "edit = " + q(l.edit), "library_switch = " + q(l.librarySwitch), "discs = " + q(l.discs), "panel_head = " + q(l.panelHead), "spoken_panel = " + q(l.spokenPanel), "pages = [" + l.pages.filter(p => p.shown).map(p => q(p.id)).join(", ") + "]"];
    for (const s of l.home) {
        lines.push("", "[[music.layout.home]]", "kind = " + q(s.kind), "look = " + q(s.look), "size = " + q(s.size), "rows = " + s.rows, "count = " + s.count);
        if (s.title !== "")
            lines.push("title = " + q(s.title));
        if (s.source !== "")
            lines.push("source = " + q(s.source));
        if (!s.all)
            lines.push("all = false");
    }
    lines.push("", "[music.lyrics]", "look = " + q(l.lyrics));
    return lines.join("\n") + "\n";
}
