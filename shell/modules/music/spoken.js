.pragma library

// Podcasts and audiobooks: pure words and sums for the
// music module and the designs. Times in seconds.

// Skip back and forward per kind (podcast 15/30 s, book 30/30 s).
function skips(media) {
    return media === "audiobook" ? [30, 30] : [15, 30];
}

function spoken(media) {
    return media === "audiobook" || media === "podcast";
}

// The tabs beside now playing, in order: music Up next | Lyrics; a book
// with chapters Chapters only (Chapters | Up next with `look`
// "chapters+queue"); an episode or a book without chapters none (Up next |
// Lyrics with "chapters+queue"): what plays next means little there.
function sideTabs(media, chapterCount, look) {
    const both = !spoken(media) || look === "chapters+queue";
    if (chapterCount > 0)
        return both ? ["chapters", "queue"] : ["chapters"];
    return both ? ["queue", "lyrics"] : [];
}

// "11 h 48 min", "58 min", "40 s".
function hm(sec) {
    const s = Math.max(0, Math.round(isFinite(sec) ? sec : 0));
    if (s < 60)
        return s + " s";
    const m = Math.round(s / 60);
    return m >= 60 ? Math.floor(m / 60) + " h " + (m % 60 < 10 ? "0" : "") + m % 60 + " min" : m + " min";
}

// "6 h 51 min left".
function left(sec) {
    return hm(sec) + " left";
}

// "42 %".
function pct(f) {
    return Math.round(Math.max(0, Math.min(1, isFinite(f) ? f : 0)) * 100) + " %";
}

// The chapter at `pos`: its index, -1 before the first or without any.
function chapterAt(chapters, pos) {
    if (!chapters || chapters.length === 0)
        return -1;
    let i = -1;
    for (let k = 0; k < chapters.length; k++) {
        if (pos >= chapters[k].start)
            i = k;
    }
    return i;
}

// A book's or an episode's state: "new", "in_progress", "played".
function state(progress) {
    if (!progress)
        return "new";
    if (progress.finished)
        return "played";
    return progress.position > 0 ? "in_progress" : "new";
}

// 0-1 of a progress (finished: 1).
function fraction(progress) {
    if (!progress)
        return 0;
    if (progress.finished)
        return 1;
    return progress.duration > 0 ? Math.max(0, Math.min(1, progress.position / progress.duration)) : 0;
}

// What a book or an episode says about where it is: "6 h 51 min left",
// "Finished", or its length.
function progressText(item) {
    const p = item?.progress ?? null;
    const st = state(p);
    if (st === "played")
        return item?.kind === "episode" ? "Played" : "Finished";
    const d = p?.duration > 0 ? p.duration : (item?.duration ?? 0);
    if (st === "in_progress")
        return left(d - p.position);
    return d > 0 ? hm(d) : "";
}

const days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
// "Thu 19 Nov" (unix ms; "" without).
function day(ms) {
    if (!ms)
        return "";
    const d = new Date(ms);
    return days[d.getDay()] + " " + d.getDate() + " " + months[d.getMonth()];
}

// A book's line under its title: "Read by Tom Avery · 11 h 48 min ·
// 24 chapters · 2024".
function bookFacts(b) {
    const parts = [];
    if (b?.narrators?.length > 0)
        parts.push("Read by " + b.narrators.join(", "));
    if (b?.duration > 0)
        parts.push(hm(b.duration));
    if (b?.chapters?.length > 0)
        parts.push(b.chapters.length + (b.chapters.length === 1 ? " chapter" : " chapters"));
    if (b?.year)
        parts.push(String(b.year));
    return parts.join(" · ");
}

// A series place as shown: "#3", "#2.5"; one that does not
// start with a number as it is ("Book 3", "Prequel"); none "".
function placeText(p) {
    const s = String(p ?? "").trim();
    return s === "" ? "" : /^\d/.test(s) ? "#" + s : s;
}

// "Book 3" for a numbered place, else the place as it is; none "".
function bookWord(p) {
    const s = String(p ?? "").trim();
    return s === "" ? "" : /^\d/.test(s) ? "Book " + s : s;
}

// Series places in order, as the service sorts them:
// numbered by the number ("Book 3" = 3, "2.5"), then other text, then none.
function placeCmp(a, b) {
    const num = p => {
        const m = /\d+(\.\d+)?/.exec(String(p ?? ""));
        return m ? parseFloat(m[0]) : null;
    };
    const rank = p => String(p ?? "").trim() === "" ? 2 : num(p) === null ? 1 : 0;
    return rank(a) - rank(b) || (num(a) ?? 0) - (num(b) ?? 0) || String(a ?? "").localeCompare(String(b ?? ""), undefined, {
        numeric: true,
        sensitivity: "base"
    });
}

// "Audiobook · Saltmarsh Chronicles #2".
function bookKind(b) {
    if (!b?.series)
        return "Audiobook";
    return "Audiobook · " + b.series + (b.series_pos ? " " + placeText(b.series_pos) : "");
}

// The group of a date on Latest episodes: "This week"
// (the last 7 days), "Last week" (7-14 days), "Earlier".
function weekGroup(ms, now) {
    if (!ms)
        return "Earlier";
    const days = (now - ms) / 86400000;
    return days < 7 ? "This week" : days < 14 ? "Last week" : "Earlier";
}

// An author's, a series' or a collection's line: "3 of 7 finished ·
// 12 h 5 min" (a series or a collection), "4 books" (an author); "" for none.
function groupLine(g) {
    if (!g)
        return "";
    const n = g.books ?? 0;
    if (g.kind === "author")
        return n + (n === 1 ? " book" : " books");
    const noun = g.media === "podcast" ? (n === 1 ? " episode" : " episodes") : (n === 1 ? " book" : " books");
    const parts = [];
    if (n > 0)
        parts.push((g.finished ?? 0) > 0 ? g.finished + " of " + n + " finished" : n + noun);
    if ((g.duration ?? 0) > 0)
        parts.push(hm(g.duration));
    return parts.join(" · ");
}

// What a spoken item without art shows: the
// kind's glyph ("" = not spoken: the music placeholder).
function artGlyph(item) {
    const k = item?.kind ?? "";
    if (k === "book" || (k === "track" && item.media === "audiobook"))
        return "auto_stories";
    if (k === "show" || k === "episode" || (k === "track" && item.media === "podcast"))
        return "podcasts";
    if (k === "series")
        return "collections_bookmark";
    if (k === "collection")
        return item.media === "podcast" ? "playlist_play" : "collections_bookmark";
    return "";
}

// The word under the glyph at hero size.
function artWord(item) {
    const g = artGlyph(item);
    return g === "auto_stories" ? "audiobook" : g === "podcasts" ? "podcast" : g === "" ? "" : item.kind === "series" ? "series" : "collection";
}

// What the tint follows, so an item keeps its colour everywhere: a book
// (and its queue entry) by id, a show's episodes and queue entries by the
// show, a group by its name.
function artKey(item) {
    const k = item?.kind ?? "";
    if (k === "episode")
        return item.show ?? item.show_id ?? "";
    if (k === "show")
        return item.title ?? "";
    if (k === "track")
        return item.media === "podcast" ? (item.album ?? "") : (item.id ?? "");
    if (k === "series" || k === "collection")
        return item.name ?? item.id ?? "";
    return item?.id ?? "";
}

// A stable index 0..n-1 for a key (FNV-1a).
function hashIndex(key, n) {
    let h = 2166136261;
    const s = String(key ?? "");
    for (let i = 0; i < s.length; i++) {
        h ^= s.charCodeAt(i);
        h = Math.imul(h, 16777619) >>> 0;
    }
    return n > 0 ? h % n : 0;
}

// An author's initials ("Elsbeth Marrow" -> "EM").
function initials(name) {
    const w = String(name ?? "").split(/[\s.\-]+/).filter(x => x !== "");
    if (w.length === 0)
        return "?";
    return (w[0][0] + (w.length > 1 ? w[w.length - 1][0] : "")).toUpperCase();
}

// A book's state for the chips: "in_progress", "new" (not started),
// "played" (finished).
function bookState(b) {
    return state(b?.progress ?? null);
}

// "Oct 2026" (unix ms).
function monthYear(ms) {
    if (!ms)
        return "";
    const d = new Date(ms);
    return months[d.getMonth()] + " " + d.getFullYear();
}

// Added in the last 14 days and not started.
function isNew(b, now) {
    return state(b?.progress ?? null) === "new" && (b?.added ?? 0) > 0 && now - b.added < 14 * 86400000;
}

// A book tile's state line: {text, tone: "accent" | "done" | "quiet",
// frac (a bar when >= 0)}.
function bookLine(b, now) {
    const p = b?.progress ?? null;
    const st = state(p);
    if (st === "played")
        return {
            text: "Finished" + (p.updated ? " · " + monthYear(p.updated) : ""),
            tone: "done",
            frac: -1
        };
    const d = p?.duration > 0 ? p.duration : (b?.duration ?? 0);
    if (st === "in_progress")
        return {
            text: left(d - p.position),
            tone: "accent",
            frac: fraction(p)
        };
    const len = d > 0 ? hm(d) : "";
    return {
        text: isNew(b, now) ? "New" + (len ? " · " + len : "") : len,
        tone: "quiet",
        frac: -1
    };
}

// A book's author line with its series ("Elsbeth Marrow · Saltmarsh #2").
function bookSub(b) {
    const a = (b?.authors ?? []).join(", ");
    const s = b?.series ? b.series + (b.series_pos ? " " + placeText(b.series_pos) : "") : "";
    return [a, s].filter(x => x !== "").join(" · ");
}

// A group's count line on its tile: "4 books · 1 in progress",
// "7 books · 3 finished" (authors); series: "1 of 4 finished",
// "3 books · not started", "Finished · 5 books".
function groupState(g) {
    if (!g)
        return "";
    const n = g.books ?? 0;
    const books = n + (g.media === "podcast" ? (n === 1 ? " episode" : " episodes") : (n === 1 ? " book" : " books"));
    const fin = g.finished ?? 0;
    const prog = g.in_progress ?? 0;
    if (g.kind === "author")
        return books + (prog > 0 ? " · " + prog + " in progress" : fin > 0 ? " · " + fin + " finished" : "");
    if (n > 0 && fin >= n)
        return "Finished · " + books;
    if (fin > 0)
        return fin + " of " + n + " finished";
    return books + (prog > 0 ? " · " + prog + " in progress" : " · not started");
}

// Sorts a book list: added, title, author, series, progress, recent.
function sortBooks(list, key, desc) {
    const v = list.slice();
    const t = x => String(x ?? "").toLowerCase();
    const cmp = {
        added: (a, b) => (b.added ?? 0) - (a.added ?? 0),
        recent: (a, b) => (b.progress?.updated ?? 0) - (a.progress?.updated ?? 0),
        progress: (a, b) => fraction(b.progress ?? null) - fraction(a.progress ?? null),
        title: (a, b) => t(a.title).localeCompare(t(b.title)),
        author: (a, b) => t((a.authors ?? [])[0]).localeCompare(t((b.authors ?? [])[0])) || t(a.title).localeCompare(t(b.title)),
        series: (a, b) => (a.series ? 0 : 1) - (b.series ? 0 : 1) || t(a.series).localeCompare(t(b.series)) || placeCmp(a.series_pos, b.series_pos) || (a.year ?? 1e9) - (b.year ?? 1e9) || t(a.title).localeCompare(t(b.title), undefined, {
                numeric: true
            })
    }[key] ?? (() => 0);
    v.sort(cmp);
    return desc ? v.reverse() : v;
}
