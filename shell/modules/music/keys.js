.pragma library
.import "../windows/keymap.js" as Km

// The music app's keymap: one table for every place (window, float,
// drawer, dock, widget), the key handler (designs' MusicKeys) and the
// cheat sheet (?) both read it, so the sheet never drifts from what the
// keys do. Pure functions, no Qt objects: tools/music-keys-test runs them.
//
// A key is a combo string: modifiers in the order ctrl, alt, shift, then
// the key's name ("space", "left", "a", "1", ",", "?"); a chord is two
// combos with a space ("g h"). Symbols are named by the character they
// type, without shift ("?" is Shift+/ on one layout, Shift+ß on another).
//
// An entry: {group, act, arg, keys, text, show}. `act` is what the handler
// runs (with `arg`); an entry without `act` only describes keys the rows
// handle themselves (lists, the queue) or the Esc chain (MusicApp), for
// the sheet. `show` replaces `keys` on the sheet (Ctrl+1 … 9).

const groups = [
    {
        id: "playback",
        title: "Playback"
    },
    {
        id: "navigation",
        title: "Navigation"
    },
    {
        id: "go",
        title: "Go to"
    },
    {
        id: "lists",
        title: "Lists and queue"
    }
];

const keymap = [
    {
        group: "playback",
        act: "toggle",
        keys: ["space"],
        text: "Play / pause"
    },
    {
        group: "playback",
        act: "next",
        keys: ["ctrl+right"],
        text: "Next track"
    },
    {
        group: "playback",
        act: "prev",
        keys: ["ctrl+left"],
        text: "Previous track"
    },
    {
        group: "playback",
        act: "seek",
        arg: 5,
        keys: ["right"],
        text: "Forward 5 s"
    },
    {
        group: "playback",
        act: "seek",
        arg: -5,
        keys: ["left"],
        text: "Back 5 s"
    },
    {
        group: "playback",
        act: "seek",
        arg: 30,
        keys: ["shift+right"],
        text: "Forward 30 s"
    },
    {
        group: "playback",
        act: "seek",
        arg: -30,
        keys: ["shift+left"],
        text: "Back 30 s"
    },
    {
        group: "playback",
        act: "volume",
        arg: 5,
        keys: ["up", "+"],
        text: "Volume up"
    },
    {
        group: "playback",
        act: "volume",
        arg: -5,
        keys: ["down", "-"],
        text: "Volume down"
    },
    {
        group: "playback",
        act: "mute",
        keys: ["m"],
        text: "Mute"
    },
    {
        group: "playback",
        act: "shuffle",
        keys: ["s"],
        text: "Shuffle"
    },
    {
        group: "playback",
        act: "repeat",
        keys: ["r"],
        text: "Repeat: off, all, one"
    },
    {
        group: "playback",
        act: "autoplay",
        keys: ["a"],
        text: "Autoplay on / off"
    },
    {
        group: "playback",
        act: "side",
        arg: "lyrics",
        keys: ["l"],
        text: "Lyrics"
    },
    {
        group: "playback",
        act: "side",
        arg: "queue",
        keys: ["q"],
        text: "Queue"
    },
    {
        group: "playback",
        act: "star",
        keys: ["f"],
        text: "Star the playing track"
    },
    {
        group: "navigation",
        act: "filter",
        keys: ["ctrl+f"],
        text: "Search (this page's filter)"
    },
    {
        group: "navigation",
        act: "search",
        keys: ["ctrl+k", "/"],
        text: "Search everything"
    },
    {
        group: "navigation",
        act: "back",
        keys: ["alt+left", "backspace"],
        text: "Back"
    },
    {
        group: "navigation",
        act: "forward",
        keys: ["alt+right"],
        text: "Forward"
    },
    {
        group: "navigation",
        act: "page",
        keys: ["ctrl+1", "ctrl+2", "ctrl+3", "ctrl+4", "ctrl+5", "ctrl+6", "ctrl+7", "ctrl+8", "ctrl+9"],
        show: ["ctrl+1…9"],
        text: "A page of the navigation"
    },
    {
        group: "navigation",
        act: "now",
        keys: ["ctrl+l"],
        text: "Now playing"
    },
    {
        group: "navigation",
        act: "look",
        keys: ["ctrl+,"],
        text: "Look menu"
    },
    {
        group: "navigation",
        act: "edit",
        keys: ["ctrl+e"],
        text: "Edit layout"
    },
    {
        group: "navigation",
        act: "help",
        keys: ["?"],
        text: "These keys"
    },
    {
        group: "navigation",
        keys: ["escape"],
        text: "Close, then back"
    },
    {
        group: "go",
        act: "go",
        arg: "home",
        keys: ["g h"],
        text: "Home"
    },
    {
        group: "go",
        act: "go",
        arg: "albums",
        keys: ["g a"],
        text: "Albums"
    },
    {
        group: "go",
        act: "go",
        arg: "artists",
        keys: ["g r"],
        text: "Artists"
    },
    {
        group: "go",
        act: "go",
        arg: "playlists",
        keys: ["g p"],
        text: "Playlists"
    },
    {
        group: "go",
        act: "go",
        arg: "songs",
        keys: ["g s"],
        text: "Songs"
    },
    {
        group: "lists",
        keys: ["up", "down"],
        text: "Move"
    },
    {
        group: "lists",
        keys: ["enter"],
        text: "Play from here / open"
    },
    {
        group: "lists",
        keys: ["shift+enter"],
        text: "Play next"
    },
    {
        group: "lists",
        keys: ["ctrl+enter"],
        text: "Add to queue"
    },
    {
        group: "lists",
        keys: ["menu", "shift+f10"],
        text: "The item's menu"
    },
    {
        group: "lists",
        keys: ["delete"],
        text: "Remove (queue)"
    },
    {
        group: "lists",
        keys: ["alt+up", "alt+down"],
        text: "Move up / down (queue)"
    }
];

// The engine (combos, chords, the field and grid rules, the sheet) is
// shared with the calendar app: modules/windows/keymap.js.
const chordTimeout = Km.chordTimeout;

function combo(key, text, mods) {
    return Km.combo(key, text, mods);
}
function find(c) {
    return Km.find(keymap, c);
}
function prefixes() {
    return Km.prefixes(keymap);
}
function inField(c) {
    return Km.inField(c);
}
function argOf(e, c) {
    if (e.act === "page")
        return parseInt(c.slice(-1));
    return e.arg;
}
// One key press: see keymap.js step().
function step(pending, c, ctx) {
    return Km.step(keymap, pending, c, ctx, argOf);
}
// What may follow a chord's first key, for the hint: [{key, text}].
function continuations(pending) {
    return Km.continuations(keymap, pending);
}
function cap(k) {
    return Km.cap(k);
}
function caps(k) {
    return Km.caps(k);
}
// The cheat sheet: [{title, rows: [{keys: [caps(k)], text}]}].
function sheet() {
    return Km.sheet(groups, keymap);
}
