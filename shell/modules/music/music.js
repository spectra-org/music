.pragma library

// Words of the music module: times, error kinds and the names
// of sorts, lists and shelves. Pure functions, shared by the Music
// singleton (which forwards them) and the layout store.

// Seconds as m:ss (h:mm:ss from an hour).
function fmt(sec) {
    const s = Math.floor(isFinite(sec) && sec > 0 ? sec : 0);
    const h = Math.floor(s / 3600);
    const m = Math.floor(s % 3600 / 60);
    const r = s % 60;
    const mm = h > 0 && m < 10 ? "0" + m : "" + m;
    return (h > 0 ? h + ":" : "") + mm + ":" + (r < 10 ? "0" : "") + r;
}

// A total as "43 min" or "2 h 5 min".
function fmtLong(sec) {
    const m = Math.round((sec > 0 ? sec : 0) / 60);
    return m >= 60 ? Math.floor(m / 60) + " h " + m % 60 + " min" : m + " min";
}

// "1 album", "3 albums" ("" without a number).
function count(n, word) {
    return n === undefined || n === null ? "" : n + " " + word + (n === 1 ? "" : "s");
}

// An error kind for people (never server text).
function errorText(kind) {
    return ({
            auth: "Navidrome refused the login",
            proxy_auth: "The proxy in front of Navidrome refused the login",
            not_found: "Server not found at that address",
            server: "The server had an error",
            bad_reply: "The server sent something unexpected",
            timeout: "The server did not answer in time",
            network: "No connection to the server",
            no_password: "No password stored",
            password_file: "The password file can't be read",
            password_command: "The password command failed",
            keyring: "The keyring can't be read",
            keyring_locked: "The keyring is locked",
            player: "The player (mpv) is missing or crashed",
            offline: "Offline",
            disabled: "Music is off",
            bad_request: "This needs a newer Spectra daemon"
        })[kind] ?? (kind ? "Error: " + kind : "Error");
}

// Why the player (mpv) is not running, for people; "" while it is fine.
function playerErrorText(kind) {
    return ({
            not_found: "Can't play: mpv not found",
            start: "Can't play: mpv could not be started",
            no_ipc: "Can't play: mpv did not answer",
            crashed: "The player stopped; restarting it"
        })[kind] ?? (kind ? "Can't play" : "");
}

// The sorts of the Albums and Songs pages.
const sorts = [
    {
        key: "newest",
        text: "Newest"
    },
    {
        key: "recent",
        text: "Recently played"
    },
    {
        key: "frequent",
        text: "Most played"
    },
    {
        key: "random",
        text: "Random"
    },
    {
        key: "alpha",
        text: "A–Z"
    },
    {
        key: "starred",
        text: "Starred"
    }
];

function shelfTitle(shelf) {
    return ({
            recent: "Recently played",
            newest: "Newest albums",
            starred: "Starred",
            random: "Random albums",
            frequent: "Most played albums",
            playlist: "From your playlists",
            genre: "Genre",
            top_artists: "Top artists",
            recent_songs: "Recently added songs",
            top_songs: "Most played songs",
            continue_books: "Your audiobooks in progress",
            continue_episodes: "Podcasts: continue listening"
        })[shelf] ?? shelf;
}

// A Home section's tag beside its title ("this month"): what
// its list is counted over; "" = none. Play counts are all time (Subsonic
// keeps no dates for them).
function shelfTag(shelf) {
    return ({
            frequent: "all time",
            top_songs: "all time",
            top_artists: "all time",
            random: "new each sync"
        })[shelf] ?? "";
}

// state.music as the daemon's defaults, used without a daemon (Music).
const defaultInfo = {
    enable: false,
    place: "window",
    window: "float",
    close: "hide",
    shuffle_button: false,
    position: "right",
    monitor: "main",
    monitors: [],
    home: ["recent", "newest", "starred", "random"],
    home_look: "shelves",
    status: "off",
    error: null,
    player_error: null,
    server: null,
    hidden: false,
    player: null,
    library: {
        status: "never",
        synced_at: null,
        albums: 0,
        artists: 0,
        tracks: 0
    },
    autoplay: {
        on: true,
        enable: true,
        history: 50,
        source: "subsonic"
    }
};

// An artist's albums by release type: the `release` the daemon sends
// per album (OpenSubsonic releaseTypes), else a guess: someone else's
// album (album artist) appears on, 1-3 songs a single, 4-6 an EP, else an
// album. Groups in page order, each with its title.
const releases = [
    {
        key: "album",
        text: "Albums"
    },
    {
        key: "ep",
        text: "EPs"
    },
    {
        key: "single",
        text: "Singles"
    },
    {
        key: "compilation",
        text: "Compilations"
    },
    {
        key: "live",
        text: "Live"
    },
    {
        key: "appears_on",
        text: "Appears on"
    }
];
function releaseOf(album, artistId) {
    const r = album?.release;
    if (releases.some(g => g.key === r))
        return r;
    if (artistId && album?.artist_id && album.artist_id !== artistId)
        return "appears_on";
    const n = album?.songs ?? 0;
    if (n >= 1 && n <= 3)
        return "single";
    if (n >= 4 && n <= 6)
        return "ep";
    return "album";
}
// The line under an album on an artist page: the year
// alone (the artist is the page's), except under Appears on (someone
// else's album: artist · year). `fields`: the Albums page's, else artist
// and year.
function releaseFields(fields, key) {
    const f = fields ?? ["artist", "year"];
    return key === "appears_on" ? f : f.filter(k => k !== "artist");
}
// [{key, text, items}] for the non-empty groups.
function releaseGroups(albums, artistId) {
    const by = {};
    for (const a of albums ?? []) {
        const k = releaseOf(a, artistId);
        (by[k] = by[k] ?? []).push(a);
    }
    return releases.filter(g => by[g.key]).map(g => ({
                key: g.key,
                text: g.text,
                items: by[g.key]
            }));
}

// A page's local filter: every word of `query` in one of `fields`
// of the item, case and accents ignored.
function fold(s) {
    return String(s ?? "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
}
function filterItems(items, query, fields) {
    const words = fold(query).split(/\s+/).filter(w => w !== "");
    if (words.length === 0)
        return items ?? [];
    return (items ?? []).filter(it => {
        const hay = fields.map(f => fold(it[f])).join(" ");
        return words.every(w => hay.includes(w));
    });
}

// Ids are scoped by account: "<account>:<id>". An unscoped one (an older
// service, a layout kept in memory) is the same item as the scoped one
// with that id.
const scopedRe = /^[A-Za-z0-9._-]{1,64}:/;
function plainId(id) {
    const s = String(id ?? "");
    const m = s.match(scopedRe);
    return m ? s.slice(m[0].length) : s;
}
function sameId(a, b) {
    if (a === b)
        return true;
    if (typeof a !== "string" || typeof b !== "string" || a === "" || b === "")
        return false;
    const sa = scopedRe.test(a), sb = scopedRe.test(b);
    return sa !== sb && plainId(a) === plainId(b);
}
