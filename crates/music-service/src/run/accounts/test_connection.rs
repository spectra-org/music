//! `account_test`: Test connection for the add form or an
//! account there already; the answer in `state.music.check`. Nothing is
//! saved, nothing reaches the keyring.

use spectra_music_core::model::{MusicAccountCheck, MusicAccountForm};

use crate::check::{self, Target};
use crate::config::Kind;
use crate::http::Basic;
use crate::subsonic::Creds;

use super::super::*;

fn filled(v: &Option<String>) -> Option<String> {
    v.clone().filter(|s| !s.trim().is_empty())
}

/// What the form says to test.
pub(super) fn target_of(f: &MusicAccountForm) -> Target {
    let abs = f.kind == "audiobookshelf";
    let user = filled(&f.username);
    let password = filled(&f.password);
    let creds = if abs {
        filled(&f.token)
            .filter(|_| f.method == "token")
            .map(Creds::ApiKey)
    } else {
        user.clone()
            .zip(password.clone())
            .map(|(user, password)| Creds::Token { user, password })
    };
    let basic = f.proxy.then(|| {
        let u = filled(&f.proxy_username).or(user.clone())?;
        let p = filled(&f.proxy_password).or(password.clone())?;
        Some(Basic {
            user: u,
            password: p,
        })
    });
    Target {
        abs,
        url: f.url.clone(),
        basic: basic.flatten(),
        creds,
    }
}

impl Worker {
    pub(in crate::run) fn test_connection(
        &mut self,
        acc: Option<&str>,
        form: Option<&MusicAccountForm>,
    ) -> Result<(), &'static str> {
        let (name, account, target) = match (acc, form) {
            (Some(n), _) => {
                let a = self
                    .catalog
                    .iter()
                    .find(|e| e.account.name == n)
                    .ok_or("not_found")?
                    .account
                    .clone();
                (n.to_string(), Some(a), None)
            }
            (None, Some(f)) => (f.name.trim().to_string(), None, Some(target_of(f))),
            _ => return Err("bad_request"),
        };
        self.check_round += 1;
        let round = self.check_round;
        self.check = Some(MusicAccountCheck {
            account: name.clone(),
            step: "checking".into(),
            ..Default::default()
        });
        let (t, salt, secrets, tx) = (
            self.deps.transport.clone(),
            self.deps.salt.clone(),
            self.deps.secrets.clone(),
            self.tx.clone(),
        );
        spectra_rt::spawn(async move {
            let target = match (target, account) {
                (Some(t), _) => t,
                (None, Some(a)) => {
                    // An account there: its own secrets, as connecting does.
                    let (creds, basic) = match login(&a, &secrets).await {
                        Ok((c, b)) => (Some(c), b),
                        Err(_) => (None, None),
                    };
                    Target {
                        abs: a.kind == Kind::Audiobookshelf,
                        url: a.url.clone(),
                        basic,
                        creds,
                    }
                }
                (None, None) => return,
            };
            let mut check = check::run(&t, &salt, target).await;
            check.account = name;
            let _ = tx.send(Msg::Checked { round, check });
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_form_says_what_to_test() {
        let mut f = MusicAccountForm {
            kind: "subsonic".into(),
            url: "https://m.example.net".into(),
            username: Some("me".into()),
            password: Some("pw".into()),
            proxy: true,
            ..Default::default()
        };
        let t = target_of(&f);
        assert!(matches!(t.creds, Some(Creds::Token { .. })));
        assert_eq!(t.basic.as_ref().map(|b| b.user.as_str()), Some("me"));
        f.password = Some(String::new());
        let t = target_of(&f);
        assert!(t.creds.is_none() && t.basic.is_none(), "nothing to send");
        let f = MusicAccountForm {
            kind: "audiobookshelf".into(),
            method: "browser".into(),
            token: Some("t".into()),
            ..Default::default()
        };
        assert!(target_of(&f).abs && target_of(&f).creds.is_none());
    }
}
