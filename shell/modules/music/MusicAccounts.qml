pragma Singleton

import QtQuick
import Quickshell
import "."
import "../../core"
import "../accounts/accounts.js" as Accounts

// The accounts manager's data (the accounts kit's provider): every account from
// `state.music.accounts` (server, sign-in, store counts, sync, libraries,
// what the app changed), the sign-in the service runs
// (`state.music.signin`), and the actions. What the app changes goes to
// music/accounts.json in the service, never to music.toml.
Singleton {
    id: root

    readonly property var list: Music.accounts
    readonly property var signin: Music.info.signin ?? null
    // Accounts with a problem (on, and an error or a failed sync).
    readonly property var problems: list.filter(a => a.enabled !== false && (a.status === "error" || a.sync?.status === "error"))
    readonly property bool syncing: Music.syncing || list.some(a => ["syncing", "waiting"].includes(a.sync?.status ?? ""))
    readonly property bool offline: list.length > 0 && list.filter(a => a.enabled !== false).every(a => a.status === "offline")
    // The sidebar row's word: "1 problem", "Syncing", "Offline" or "".
    readonly property string note: problems.length > 0 ? (problems.length === 1 ? "1 problem" : problems.length + " problems") : syncing ? "Syncing" : offline ? "Offline" : ""

    function find(name: string): var {
        return list.find(a => a.name === name) ?? null;
    }

    // --- Actions --------------------------------------------------------------

    function syncAll(): void {
        Music.act("sync", {}, null);
    }
    function sync(name: string): void {
        Music.act("sync", {
            account: name
        }, null);
    }
    function stop(): void {
        Music.act("sync_stop", {}, null);
    }
    function setEnabled(name: string, on: bool): void {
        Music.act("account_enable", {
            account: name,
            on: on
        }, null);
    }
    function setAutoSync(name: string, on: bool): void {
        Music.act("account_auto_sync", {
            account: name,
            on: on
        }, null);
    }
    function setLibrary(name: string, id: string, mode: string, cb: var): void {
        Music.act("library_mode", {
            account: name,
            library: id,
            mode: mode
        }, cb ?? null);
    }
    function reset(name: string): void {
        Music.act("account_reset", {
            account: name
        }, null);
    }
    function remove(name: string): void {
        Music.act("account_remove", {
            account: name
        }, null);
    }
    function logout(name: string): void {
        Music.act("account_logout", {
            account: name
        }, null);
    }
    // form: {kind, name, url, username, password, proxy, proxy_username,
    // proxy_password, method, token}; cb(reply): started or why not.
    function add(form: var, cb: var): void {
        Music.act("account_add", {
            form: form
        }, cb);
    }
    function login(name: string, form: var, cb: var): void {
        Music.act("account_login", {
            account: name,
            form: form
        }, cb);
    }
    function paste(address: string): void {
        Music.act("account_paste", {
            address: address
        }, null);
    }
    // Test connection: the form's server, or an account's; the answer in
    // `check` (nothing is saved). A test the service refused or never got
    // (an older service answers `bad_request`; none running: `offline`).
    property var failedCheck: null
    readonly property var check: failedCheck ?? Music.info.check ?? null
    function testDone(name: string): var {
        return r => {
            if (!r.ok)
                root.failedCheck = {
                    account: name,
                    step: "done",
                    ok: false,
                    problem: r.error === "bad_request" ? "old_service" : r.error === "offline" ? "no_service" : (r.error ?? "server")
                };
        };
    }
    function test(form: var): void {
        failedCheck = null;
        Music.act("account_test", {
            form: form
        }, testDone((form?.name ?? "").trim()));
    }
    function testAccount(name: string): void {
        failedCheck = null;
        Music.act("account_test", {
            account: name
        }, testDone(name));
    }
    // A test's line and hint: {tone: "ok"|"warn"|"error"|"busy", text, hint}.
    // The kit's line with music's words where they differ.
    function checkLine(c: var, kind: string): var {
        const abs = kind === "audiobookshelf";
        const bits = [];
        if (c?.open_subsonic)
            bits.push("OpenSubsonic");
        if (c?.openid)
            bits.push("browser sign-in on");
        return Accounts.checkLine(c, {
            server: kindName(kind),
            bits: bits,
            warns: {
                no_openid: "Browser sign-in (OpenID Connect) is off in this Audiobookshelf: use its user and password or an API key."
            },
            problems: {
                not_found: ["Nothing there (404)", abs ? "Use the address Audiobookshelf's web UI has." : "Use the address the web UI has, without /rest."],
                auth: [abs ? "The token was refused" : "Wrong user or password", abs ? "Make a new API key in Audiobookshelf (Settings › API Keys)." : "The server answered, but did not take them."],
                not_subsonic: ["That is not a Subsonic server", "Check the address (the web UI's, without /rest)."],
                not_abs: ["That is not Audiobookshelf", "Check the address: the server's, not a page of its web UI (no /login at the end)."],
                blocked: ["Something in front refused the request", "Not a login Spectra can answer (only HTTP Basic is): let " + (abs ? "/status, /auth/ and /api/" : "/rest/") + " through to the server."],
                old_service: ["The music service is older than the app", "Restart it: spectra-music restart (playback goes on)."],
                no_service: ["The music service is not running", "It starts on use; try again in a moment."]
            }
        });
    }
    function cancel(): void {
        Music.act("account_cancel", {}, null);
    }
    function openServer(a: var): void {
        if (a?.url)
            AppScope.openUrl(a.url);
    }
    function copyConfig(a: var): void {
        Quickshell.clipboardText = a?.config ?? "";
    }
    // The browser address of a waiting sign-in, opened once (the app's own
    // session, not the service's).
    property string opened: ""
    onSigninChanged: {
        const u = signin?.step === "browser" ? (signin.url ?? "") : "";
        if (u !== "" && u !== opened && Music.fakeInfo === null) {
            opened = u;
            AppScope.openUrl(u);
        }
    }

    // --- Words ------------------------------------------------------------------

    function kindName(kind: string): string {
        return kind === "audiobookshelf" ? "Audiobookshelf" : "Subsonic";
    }
    function kindIcon(kind: string): string {
        return kind === "audiobookshelf" ? "auto_stories" : "library_music";
    }
    function kindTertiary(kind: string): bool {
        return kind === "audiobookshelf";
    }
    // The kit's words with music's own.
    function errorText(kind: string, a: var): string {
        const abs = a?.kind === "audiobookshelf";
        return Accounts.errorText(kind, {
            auth: abs ? "Sign-in expired" : "Wrong user or password",
            store: "The library store failed",
            not_keyring: "Signed in by file or command: change it in music.toml",
            no_openid: "OpenID Connect is not on in Audiobookshelf",
            redirect_rejected: "Audiobookshelf does not allow the sign-in to come back to " + (a?.redirect || "this app") + (a?.redirect === "spectramusic://oauth" ? " (nor to its own app's audiobookshelf://oauth)" : "") + ". An admin adds it under Settings › Authentication › OpenID Connect › Allowed Mobile Redirect URIs; or sign in with a password or an API key.",
            wrong_password: "Wrong user or password",
            session_lost: "Audiobookshelf lost the sign-in; try again",
            proxy_in_front: "A login page answered instead of Audiobookshelf"
        });
    }
    function authText(a: var): string {
        const p = a?.proxy ? " + proxy" : "";
        return ({
                password: "Password" + p + " · keyring",
                api_key: "API key" + p,
                password_file: "Password file or command" + p,
                keyring_token: "Browser or token" + p + " · keyring"
            })[a?.auth ?? ""] ?? "";
    }
    // How long ago, in words ("3 min ago", "2 h ago", "yesterday").
    function ago(ms: real): string {
        return Accounts.ago(Music.now, ms);
    }
    function took(ms: real): string {
        return Accounts.took(ms);
    }
    readonly property var phaseText: ({
            catalog: "Catalog",
            albums: "Albums",
            playlists: "Playlists",
            starred: "Starred",
            items: "Books and shows"
        })
    // The account's one state line: {text, tone: ""|"primary"|"error"|"warn", icon}.
    function stateOf(a: var): var {
        const s = a?.sync ?? {};
        if (a?.enabled === false)
            return {
                text: "Turned off in the app",
                tone: "",
                icon: "power_settings_new"
            };
        if (s.status === "syncing") {
            const ph = phaseText[s.phase ?? ""] ?? "Syncing";
            return {
                text: ph + (s.total > 0 ? " · " + s.done.toLocaleString(Qt.locale(), "f", 0) + " of " + s.total.toLocaleString(Qt.locale(), "f", 0) : ""),
                tone: "primary",
                icon: "sync"
            };
        }
        // A locked keyring (autologin): connects once it unlocks.
        if (a?.status === "keyring")
            return {
                text: "Waiting for the keyring to unlock",
                tone: "",
                icon: "lock_clock"
            };
        if (s.status === "waiting")
            return {
                text: "Sync waiting for the server",
                tone: "primary",
                icon: "sync"
            };
        if (a?.status === "error")
            return {
                text: errorText(a.error ?? "", a),
                tone: "error",
                icon: "error"
            };
        if (a?.status === "offline")
            return {
                text: "Offline · stored copy",
                tone: "",
                icon: "cloud_off"
            };
        if (s.status === "error" || s.status === "offline")
            return {
                text: "Last sync failed · " + errorText(s.error ?? "", a),
                tone: "error",
                icon: "error"
            };
        if (a?.status === "connecting")
            return {
                text: "Connecting…",
                tone: "",
                icon: "sync"
            };
        if (a?.auto_sync === false)
            return {
                text: "Sync paused · last " + ago(s.synced_at ?? 0),
                tone: "warn",
                icon: "pause_circle"
            };
        return {
            text: "Synced " + ago(s.synced_at ?? 0),
            tone: "",
            icon: ""
        };
    }
    // The fix for an account's problem, if there is one in the app.
    function needsSignIn(a: var): bool {
        return a?.enabled !== false && a?.status === "error" && ["auth", "no_password", "proxy_auth"].includes(a?.error ?? "") && !["api_key", "password_file"].includes(a?.auth ?? "");
    }
    // What the store holds, as {icon, n, text} chips.
    function counts(a: var): var {
        const c = a?.counts ?? {};
        const out = [];
        const put = (icon, n, one, many) => {
            if (n > 0)
                out.push({
                    icon: icon,
                    text: n.toLocaleString(Qt.locale(), "f", 0) + " " + (n === 1 ? one : many)
                });
        };
        put("album", c.albums ?? 0, "album", "albums");
        put("person", c.artists ?? 0, "artist", "artists");
        put("music_note", c.tracks ?? 0, "song", "songs");
        put("queue_music", c.playlists ?? 0, "playlist", "playlists");
        put("auto_stories", c.books ?? 0, "book", "books");
        put("podcasts", c.shows ?? 0, "show", "shows");
        put("mic", c.episodes ?? 0, "episode", "episodes");
        return out;
    }
    function libraryMode(l: var): string {
        return l?.hidden ? "hidden" : l?.separate ? "apart" : "mixed";
    }
}
