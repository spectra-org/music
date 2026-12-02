import Quickshell
import QtQuick
import "music/keys.js" as K

// Tests for the music app's keymap. Run with run.sh (it copies
// shell/modules/music/keys.js and the shared engine,
// shell/modules/windows/keymap.js, beside it). Prints
// "KEYS OK <n>" or "KEYS FAIL ..." lines, then quits.
ShellRoot {
    Component.onCompleted: {
        let n = 0;
        let fails = 0;
        function eq(name, got, want) {
            n++;
            const g = JSON.stringify(got), w = JSON.stringify(want);
            if (g !== w) {
                fails++;
                console.log("KEYS FAIL " + name + ": got " + g + " want " + w);
            }
        }
        const S = Qt.ShiftModifier, C = Qt.ControlModifier, A = Qt.AltModifier;
        const none = {
            field: false,
            grid: false
        };
        const field = {
            field: true,
            grid: false
        };
        const grid = {
            field: false,
            grid: true
        };
        function act(c, ctx) {
            const r = K.step("", c, ctx ?? none);
            return r.act === null ? null : [r.act, r.arg ?? null];
        }

        // Combos from Qt key events.
        eq("space", K.combo(Qt.Key_Space, " ", 0), "space");
        eq("letter", K.combo(Qt.Key_M, "m", 0), "m");
        eq("shift letter", K.combo(Qt.Key_S, "S", S), "shift+s");
        eq("ctrl arrow", K.combo(Qt.Key_Right, "", C), "ctrl+right");
        eq("shift arrow", K.combo(Qt.Key_Left, "", S), "shift+left");
        eq("alt arrow", K.combo(Qt.Key_Left, "", A), "alt+left");
        eq("? without its shift (us)", K.combo(Qt.Key_Question, "?", S), "?");
        eq("? on de (shift+ß)", K.combo(Qt.Key_Question, "?", S), "?");
        eq("/ on de (shift+7)", K.combo(Qt.Key_Slash, "/", S), "/");
        eq("+ on us (shift+=)", K.combo(Qt.Key_Plus, "+", S), "+");
        eq("keypad -", K.combo(Qt.Key_Minus, "-", Qt.KeypadModifier), "-");
        eq("ctrl+comma", K.combo(Qt.Key_Comma, "", C), "ctrl+,");
        eq("ctrl+digit", K.combo(Qt.Key_3, "", C), "ctrl+3");
        eq("ctrl+k", K.combo(Qt.Key_K, "\u000b", C), "ctrl+k");
        eq("enter", K.combo(Qt.Key_Return, "\r", 0), "enter");
        eq("modifier alone", K.combo(Qt.Key_Shift, "", S), "");
        eq("super is none", K.combo(Qt.Key_M, "m", Qt.MetaModifier), "");
        eq("unknown special", K.combo(Qt.Key_F5, "", 0), "");

        eq("space toggles", act("space"), ["toggle", null]);
        eq("ctrl+right next", act("ctrl+right"), ["next", null]);
        eq("right seeks 5", act("right"), ["seek", 5]);
        eq("shift+left seeks -30", act("shift+left"), ["seek", -30]);
        eq("up volume", act("up"), ["volume", 5]);
        eq("- volume", act("-"), ["volume", -5]);
        eq("l lyrics", act("l"), ["side", "lyrics"]);
        eq("q queue", act("q"), ["side", "queue"]);
        eq("ctrl+7 page 7", act("ctrl+7"), ["page", 7]);
        eq("/ search", act("/"), ["search", null]);
        eq("backspace back", act("backspace"), ["back", null]);
        eq("? help", act("?"), ["help", null]);
        eq("a autoplay (085)", act("a"), ["autoplay", null]);
        eq("field: a types", act("a", field), null);
        eq("unbound", act("x"), null);
        eq("esc is MusicApp's", act("escape"), null);
        eq("enter is the rows'", act("enter"), null);

        // Text fields keep their keys: only Esc and Ctrl combos.
        eq("field: space types", act("space", field), null);
        eq("field: backspace edits", act("backspace", field), null);
        eq("field: m types", act("m", field), null);
        eq("field: up stays", act("up", field), null);
        eq("field: ctrl+k", act("ctrl+k", field), ["search", null]);
        eq("field: ctrl+f", act("ctrl+f", field), ["filter", null]);
        eq("field: no chord", K.step("", "g", field).pending, "");

        // Grids: arrows that reach here are at an edge and do nothing.
        eq("grid: left eaten", K.step("", "left", grid), {
            act: null,
            arg: undefined,
            pending: "",
            eat: true
        });
        eq("grid: space still", act("space", grid), ["toggle", null]);
        eq("grid: ctrl+right still", act("ctrl+right", grid), ["next", null]);

        const g = K.step("", "g", none);
        eq("g waits", [g.pending, g.eat, g.act], ["g", true, null]);
        eq("g h home", K.step("g", "h", none), {
            act: "go",
            arg: "home",
            pending: "",
            eat: true
        });
        eq("g r artists", K.step("g", "r", none).arg, "artists");
        eq("g x ends, eaten", K.step("g", "x", none), {
            act: null,
            arg: undefined,
            pending: "",
            eat: true
        });
        eq("g esc ends", K.step("g", "escape", none).pending, "");
        eq("g then space: no play", K.step("g", "space", none).act, null);
        eq("continuations", K.continuations("g").map(c => c.key).join(""), "HARPS");

        // Every acting key is bound once (the rows reuse Up/Down); the
        // sheet lists every entry.
        const seen = {};
        let dup = [];
        for (const e of K.keymap.filter(e => e.act))
            for (const k of e.keys) {
                if (seen[k])
                    dup.push(k);
                seen[k] = true;
            }
        eq("no key twice", dup, []);
        eq("no plain key is a chord prefix too", K.prefixes().filter(p => K.find(p) !== null), []);
        const rows = K.sheet().reduce((s, g) => s + g.rows.length, 0);
        eq("sheet has every entry", rows, K.keymap.length);
        eq("sheet groups", K.sheet().map(g => g.title), ["Playback", "Navigation", "Go to", "Lists and queue"]);
        eq("caps ctrl+right", K.caps("ctrl+right"), [["Ctrl", "→"]]);
        eq("caps chord", K.caps("g h"), [["G"], ["H"]]);
        eq("caps page", K.caps("ctrl+1…9"), [["Ctrl", "1…9"]]);
        eq("caps shift+f10", K.caps("shift+f10"), [["Shift", "F10"]]);

        console.log(fails === 0 ? "KEYS OK " + n : "KEYS FAIL " + fails + " of " + n);
        Qt.exit(fails === 0 ? 0 : 1);
    }
}
