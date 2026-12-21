pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../../../modules/accounts/accounts.js" as Accounts
import "../../blocks"
import "../../accounts"
import "../.."
import ".."

// Adding an account, or signing one in again: 1 the kind
// (only built ones: Subsonic, Audiobookshelf), 2 the server (address,
// name, user and password; a proxy in front), 3 the sign-in
// (Audiobookshelf: what its test found: the browser with OpenID Connect,
// its user and password with local, an API key always). The service checks
// it (a ping), stores the secrets in the keyring and keeps the account in
// music/accounts.json; it never writes music.toml.
//   again:  an account to sign in again (null: a new one)
//   finished(name), cancelled()
AccountServiceAdd {
    id: root

    property string kind: again?.kind ?? "subsonic"
    readonly property bool abs: kind === "audiobookshelf"
    property string method: "browser"
    property bool proxy: again?.proxy ?? false
    // A login in front that Spectra can answer (HTTP Basic, or a portal
    // on another host), as the test found it: only then the proxy fields.
    readonly property bool loginInFront: proxy || ["login_page", "proxy_auth"].includes(check?.problem ?? "")
    // Audiobookshelf's sign-ins as the test found them (its authMethods):
    // the browser with OpenID Connect, user and password with local, an API
    // key always; untested (signing in again, or not tested): all three.
    readonly property bool probed: abs && check?.step === "done" && check.ok === true
    readonly property var methods: ["browser", "password", "token"].filter(m => !probed || m === "token" || (m === "browser" ? check.openid : check.local) === true)

    service: MusicAccounts
    // A new account starts at the kind; signing in again at the password
    // (Subsonic) or the sign-in (Audiobookshelf).
    step: again ? (abs ? 3 : 2) : 1
    lastStep: abs ? 3 : 2
    name: again ? again.name : nameField.text.trim()
    errorExtra: ({
            kind: kind,
            redirect: signin?.redirect ?? ""
        })
    formValues: ({
            kind: kind,
            name: name,
            url: urlField.text.trim(),
            username: (abs ? absLogin.user : login.user).trim(),
            password: abs ? absLogin.password : login.password,
            proxy: proxy,
            proxy_username: proxyLogin.user.trim(),
            proxy_password: proxyLogin.password,
            method: method,
            token: tokenField.text.trim()
        })
    formKey: JSON.stringify([kind, urlField.text, nameField.text, login.user, login.password, proxy, proxyLogin.user, proxyLogin.password])
    testable: urlField.text.trim() !== ""
    fieldProblems: step === 2 && !again ? ({
            url: Accounts.urlProblem(urlField.text),
            name: Accounts.nameProblem(nameField.text, MusicAccounts.list.map(a => a.name))
        }) : ({})
    stage: step + method
    labels: again ? (abs ? ["Sign in"] : ["Password"]) : ["Kind", "Server", abs ? "Sign in" : "Done"]
    title: again ? "Sign in to " + again.name + (again.login === "needed" ? "" : " again") : "Add an account"
    browserAgain: step === 3 && signin?.step === "browser" && method === "browser"
    primaryText: step === 1 || (step === 2 && abs) ? "Next" : step === 3 && method === "browser" ? "Sign in with the browser" : again ? "Sign in" : "Add"
    onMethodsChanged: if (!methods.includes(method))
        method = methods[0]

    // 1 · The kind (only what is built).
    Grid {
        visible: root.step === 1
        width: parent.width
        columns: 2
        columnSpacing: Look.space.md
        rowSpacing: Look.space.md

        Repeater {
            model: [
                {
                    kind: "subsonic",
                    text: "Subsonic",
                    body: "Navidrome, Gonic, Airsonic, Ampache… Music, playlists, lyrics."
                },
                {
                    kind: "audiobookshelf",
                    text: "Audiobookshelf",
                    body: "Audiobooks and podcasts with progress sync."
                }
            ]

            AccountKindTile {
                required property var modelData
                width: (root.formWidth - Look.space.md) / 2
                kind: modelData.kind
                icon: MusicAccounts.kindIcon(modelData.kind)
                tertiary: MusicAccounts.kindTertiary(modelData.kind)
                title: modelData.text
                body: modelData.body
                selected: root.kind === modelData.kind
                onClicked: {
                    root.kind = modelData.kind;
                    root.flow.chose(true);
                }
            }
        }
    }

    // 2 · The server.
    Column {
        visible: root.step === 2 || (root.step === 3 && !root.again)
        width: parent.width
        spacing: Look.space.md
        enabled: root.step === 2

        Row {
            visible: !root.again
            width: parent.width
            spacing: Look.space.md

            AccountFormField {
                width: (parent.width - Look.space.md) * 2 / 3
                label: "Server address"
                field: urlField
                problem: root.problemOf("url")
                showAll: root.showProblems
                Field {
                    id: urlField
                    width: parent.width
                    fill: Theme.surfaceContainerHighest
                    placeholder: "https://music.example.net"
                }
            }
            AccountFormField {
                width: (parent.width - Look.space.md) / 3
                label: "Name"
                field: nameField
                problem: root.problemOf("name")
                showAll: root.showProblems
                Field {
                    id: nameField
                    width: parent.width
                    fill: Theme.surfaceContainerHighest
                    placeholder: root.abs ? "books" : "music"
                }
            }
        }
        AccountUserPass {
            id: login
            visible: !root.abs
            width: parent.width
            userShown: !root.again
            fillUrl: root.again?.url || urlField.text.trim()
            fillApp: "Music"
        }
        AccountSwitch {
            visible: !root.again && root.loginInFront
            width: parent.width
            text: "A login page in front"
            hint: "Authelia or HTTP Basic"
            checked: root.proxy
            onToggled: root.proxy = !root.proxy
        }
        AccountUserPass {
            id: proxyLogin
            visible: root.proxy && (!root.again || !root.abs)
            width: parent.width
            userShown: !root.again
            userLabel: "Proxy user"
            fillUrl: root.again?.url || urlField.text.trim()
            fillApp: "Music"
            passLabel: "Proxy password"
            passHint: ""
            userPlaceholder: root.abs ? "" : "the same as the server's"
            passPlaceholder: root.abs ? "" : "empty: the same"
        }
        AccountTestRow {
            add: root
            width: parent.width
            rowShown: !root.again
            line: MusicAccounts.checkLine(root.check, root.kind)
        }
    }

    // 3 · Audiobookshelf's sign-in.
    Column {
        visible: root.step === 3
        width: parent.width
        spacing: Look.space.md

        Segmented {
            interactive: !root.busy
            tabStop: true
            track: Theme.surfaceContainerHighest
            readonly property var words: ({
                    browser: {
                        icon: "open_in_browser",
                        text: "Browser"
                    },
                    password: {
                        icon: "password",
                        text: "User and password"
                    },
                    token: {
                        icon: "key",
                        text: "API key"
                    }
                })
            options: root.methods.map(m => words[m])
            current: Math.max(0, root.methods.indexOf(root.method))
            onPicked: i => root.method = root.methods[i]
        }
        AccountUserPass {
            id: absLogin
            visible: root.method === "password"
            width: parent.width
            fillUrl: root.again?.url || urlField.text.trim()
            fillApp: "Music"
            passHint: "Only to sign in: Audiobookshelf's token goes to the keyring."
        }
        AccountFormField {
            visible: root.method === "token"
            width: parent.width
            label: "API key (Audiobookshelf: Settings › API Keys)"
            Field {
                id: tokenField
                width: parent.width
                fill: Theme.surfaceContainerHighest
                password: true
            }
        }
        AccountWait {
            visible: root.method === "browser" && root.signin?.step === "browser"
            width: parent.width
            text: "Finish signing in in your browser. Your Audiobookshelf must allow " + (root.signin?.redirect ?? "spectramusic://oauth") + " under Settings › Authentication › OpenID Connect › Allowed Mobile Redirect URIs. Waiting (5 min at most)…"
        }
        AccountFormField {
            visible: root.method === "browser" && root.signin?.step === "browser"
            width: parent.width
            label: "The browser showed a page instead? Paste its address"
            Field {
                id: pasteField
                width: parent.width
                fill: Theme.surfaceContainerHighest
                placeholder: "http://localhost/spectra-music?code=…"
                submitIcon: "arrow_forward"
                onAccepted: {
                    MusicAccounts.paste(text.trim());
                    text = "";
                }
            }
        }
    }
}
