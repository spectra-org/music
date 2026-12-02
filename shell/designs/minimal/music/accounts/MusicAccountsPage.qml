pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../accounts"
import "../.."
import ".."

// The music app's accounts page (the page itself is the accounts kit's;
// Sync all and Add account are in the header, MusicHeader): the music
// detail, the music add / sign-in steps.
//   app: the MusicApp
AccountsPage {
    id: root

    property var app: null

    provider: MusicAccounts
    addHint: "Subsonic, Audiobookshelf"
    backSize: MusicLook.headerSize
    listWidth: MusicLook.accountList
    narrowAt: MusicLook.accountsNarrow

    // The header's Add account (MusicHeader) opens the page with `add`.
    readonly property bool addAsked: app?.router.page?.add === true

    onAddAskedChanged: if (addAsked) {
        pick("+");
        app.router.patch({
            add: false
        });
    }
    Component.onCompleted: {
        if (addAsked) {
            pick("+");
            app.router.patch({
                add: false
            });
        }
    }

    detail: Component {
        MusicAccountDetail {
            account: root.account
            onSignInAgain: root.again = root.account?.name ?? ""
        }
    }
    add: Component {
        MusicAccountAdd {
            again: root.again !== "" ? MusicAccounts.find(root.again) : null
            onFinished: name => root.finished(name)
            onCancelled: root.cancelled()
        }
    }
}
