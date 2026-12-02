pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../../accounts"
import "../.."
import ".."

// The selected account (built from the accounts kit's pieces): its
// problem first with the fix, the sync (progress, Sync now or
// Stop), server and sign-in (read-only: a config account's are
// music.toml's; Copy config gives the lines), what the store holds, its
// libraries as Mixed | Apart | Hidden, Sync automatically and Use this
// account, then Reset, Remove or Sign out.
//   account: a `state.music.accounts` entry
//   signInAgain(): the sign-in form for it
Item {
    id: root

    property var account: null
    signal signInAgain

    readonly property var a: account ?? ({})
    readonly property var sync: a.sync ?? {}
    readonly property bool syncing: ["syncing", "waiting"].includes(sync.status ?? "")
    readonly property var line: MusicAccounts.stateOf(a)
    readonly property bool problem: a.enabled !== false && (a.status === "error" || a.status === "offline" || sync.status === "error")
    readonly property bool libChanged: (a.changed ?? []).some(c => c.startsWith("library:"))
    property bool copied: false
    // The libraries' ids, kept while they stay the same: a
    // state push must not rebuild the rows (and their switches).
    property var libIds: []
    function keepLibIds(): void {
        const ids = (a.libraries ?? []).map(l => l.id);
        if (ids.join("\n") !== libIds.join("\n"))
            libIds = ids;
    }
    onAChanged: keepLibIds()
    Component.onCompleted: keepLibIds()

    StyledFlickable {
        id: flick
        anchors.fill: parent
        contentHeight: col.height + Look.space.xl
        clip: true

        Column {
            id: col
            width: flick.width
            spacing: Look.space.lg

            // Who it is.
            AccountDetailHeader {
                width: parent.width
                account: root.a
                icon: MusicAccounts.kindIcon(root.a.kind ?? "")
                tertiary: MusicAccounts.kindTertiary(root.a.kind ?? "")
                subtitle: MusicAccounts.kindName(root.a.kind ?? "") + " · " + (root.a.host ?? "")

                IconButton {
                    kind: "plain"
                    icon: "open_in_new"
                    accessibleName: "Open the server in the browser"
                    onClicked: MusicAccounts.openServer(root.a)
                }
                IconButton {
                    kind: "plain"
                    icon: root.copied ? "check" : "content_copy"
                    accessibleName: "Copy the config lines"
                    onClicked: {
                        MusicAccounts.copyConfig(root.a);
                        root.copied = true;
                        copiedTimer.restart();
                    }
                    Timer {
                        id: copiedTimer
                        interval: 1500
                        onTriggered: root.copied = false
                    }
                }
            }

            // The problem and its fix.
            AccountBanner {
                visible: root.problem
                width: parent.width
                offline: root.a.status === "offline"
                text: offline ? "Offline: the server can't be reached. The stored copy is shown; it is tried again by itself." : root.line.text + ". The stored copy is shown; nothing syncs or plays from this server until it is fixed."
                fixIcon: MusicAccounts.needsSignIn(root.a) ? "login" : "refresh"
                // A music.toml account with no secret yet signs in here.
                fixText: MusicAccounts.needsSignIn(root.a) ? (root.a.login === "needed" ? "Sign in" : "Sign in again") : "Try again"
                onFix: MusicAccounts.needsSignIn(root.a) ? root.signInAgain() : MusicAccounts.sync(root.a.name)
            }

            // The sync.
            AccountSyncRow {
                width: parent.width
                syncing: root.syncing
                text: root.syncing ? root.line.text : "Synced " + MusicAccounts.ago(root.sync.synced_at ?? 0) + (root.sync.took_ms ? " · took " + MusicAccounts.took(root.sync.took_ms) : "")
                done: root.sync.done ?? 0
                total: root.sync.total ?? 0
                showButton: root.a.enabled !== false
                onSyncNow: MusicAccounts.sync(root.a.name)
                onStop: MusicAccounts.stop()
            }

            // Server, sign-in, store; music.toml's fields locked.
            AccountFacts {
                readonly property bool managed: root.a.source === "config"
                width: parent.width
                keyWidth: MusicLook.accountKey
                facts: [["Server", root.a.url ?? "", managed], ["Sign-in", MusicAccounts.authText(root.a), managed], ["Holds", MusicAccounts.counts(root.a).map(c => c.text).join(" · ") || "nothing yet"], ["From", !managed ? (root.a.adopted ? "Kept in the app (moved from music.toml)" : "Added in the app (Copy config for music.toml)") : "Managed by music.toml (server and sign-in: change them there)" + (root.a.adopted ? "; a copy is kept in the app" : ""), managed]]
            }

            // Test connection: with its own secrets; nothing saved.
            Button {
                kind: "tonal"
                size: "sm"
                icon: "network_check"
                text: "Test connection"
                enabled: MusicAccounts.check?.step !== "checking"
                onClicked: MusicAccounts.testAccount(root.a.name)
            }
            AccountCheckResult {
                width: parent.width
                line: MusicAccounts.check?.account === root.a.name ? MusicAccounts.checkLine(MusicAccounts.check, root.a.kind ?? "") : null
            }

            // Libraries (Audiobookshelf).
            Column {
                visible: (root.a.libraries ?? []).length > 0
                width: parent.width
                spacing: Look.space.xs

                Item {
                    width: parent.width
                    height: Look.control.sm

                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        role: "label"
                        color: Theme.onSurfaceVariant
                        text: "LIBRARIES"
                    }
                    Button {
                        visible: root.libChanged
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        kind: "tonal"
                        size: "sm"
                        text: "Reset"
                        onClicked: MusicAccounts.reset(root.a.name)
                    }
                }
                Repeater {
                    model: root.libIds

                    MusicLibraryModeRow {
                        required property var modelData
                        width: parent.width
                        account: root.a.name ?? ""
                        library: (root.a.libraries ?? []).find(l => l.id === modelData) ?? null
                    }
                }
            }

            Rectangle {
                width: parent.width
                height: Look.stroke.hairline
                color: Theme.outlineVariant
            }

            // The explicit filter, for every account's books and podcasts.
            AccountSwitch {
                visible: root.a.kind === "audiobookshelf"
                width: parent.width
                text: "Show explicit books and podcasts"
                hint: "every account"
                checked: Music.explicitShown
                changed: (Music.spokenInfo.explicit ?? "") !== (Music.spokenInfo.explicit_config ?? "")
                onToggled: Music.setExplicit(!checked)
            }
            AccountSwitch {
                width: parent.width
                text: "Sync automatically"
                hint: "at start and every refresh; Sync now always works"
                checked: root.a.auto_sync !== false
                changed: (root.a.changed ?? []).includes("auto_sync")
                onToggled: MusicAccounts.setAutoSync(root.a.name, !checked)
            }
            AccountSwitch {
                width: parent.width
                text: "Use this account"
                hint: "off: its items leave every list until it is on again"
                checked: root.a.enabled !== false
                changed: (root.a.changed ?? []).includes("enabled")
                onToggled: MusicAccounts.setEnabled(root.a.name, !checked)
            }

            Row {
                spacing: Look.space.sm

                Button {
                    visible: (root.a.changed ?? []).length > 0
                    kind: "tonal"
                    size: "sm"
                    icon: "restart_alt"
                    text: "Reset changes"
                    onClicked: MusicAccounts.reset(root.a.name)
                }
                Button {
                    visible: !["api_key", "password_file"].includes(root.a.auth ?? "")
                    kind: "tonal"
                    size: "sm"
                    icon: "login"
                    text: root.a.login === "needed" ? "Sign in" : "Sign in again"
                    onClicked: root.signInAgain()
                }
                Button {
                    visible: root.a.source === "app"
                    kind: "tonal"
                    size: "sm"
                    icon: "delete"
                    text: "Remove"
                    onClicked: MusicAccounts.remove(root.a.name)
                }
                Button {
                    visible: root.a.source !== "app" && !["api_key", "password_file"].includes(root.a.auth ?? "")
                    kind: "tonal"
                    size: "sm"
                    icon: "logout"
                    text: "Sign out"
                    onClicked: MusicAccounts.logout(root.a.name)
                }
            }
        }
    }
}
