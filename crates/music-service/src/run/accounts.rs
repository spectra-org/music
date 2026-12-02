//! The accounts manager's actions: sync one account, stop a sync,
//! turn an account off, pause its automatic sync, set a library Mixed /
//! Apart / Hidden, drop the app's changes, add or remove an account, sign
//! in again, sign out. What the app changes goes to `music/accounts.json`
//! (`config::overlay`), never to music.toml; the service reloads on it.

use spectra_music_core::config::overlay::{self, LibraryMode, Origin, Overlay};
use spectra_music_core::model::MusicAccountForm;

use super::*;

mod info;
mod live;
pub(super) mod signin;
mod test_connection;

pub use live::soft_change;

impl Worker {
    /// An accounts action, answered; false: not one of them.
    pub(super) fn on_account_action(&mut self, bus: &Bus, id: u64, a: &MusicActionReq) -> bool {
        let acc = a.account.as_deref().unwrap_or("");
        let r = match a.action.as_str() {
            "sync" if a.account.is_some() => {
                self.refetch |= a.mode.as_deref() == Some("full");
                self.sync_account(acc)
            }
            "sync_stop" => self.stop_sync(),
            "account_enable" => self.edit_overlay(acc, |o| o.set_enabled(acc, a.on != Some(false))),
            "account_auto_sync" => {
                self.edit_overlay(acc, |o| o.set_auto_sync(acc, a.on != Some(false)))
            }
            "library_mode" => self.library_mode(acc, a.library.as_deref(), a.mode.as_deref()),
            "account_reset" => self.edit_overlay(acc, |o| o.reset(acc)),
            "account_remove" => self.remove_account(acc),
            "account_add" => self.add_account(a.form.as_deref()),
            "account_login" => self.login_again(acc, a.form.as_deref()),
            "account_paste" => match (&self.signin, a.address.as_deref()) {
                (Some(s), Some(u)) => s.paste.send(u.to_string()).map_err(|_| "bad_request"),
                _ => Err("bad_request"),
            },
            "account_cancel" => {
                self.signin = None;
                Ok(())
            }
            "account_logout" => self.logout(acc),
            "account_test" => self.test_connection(a.account.as_deref(), a.form.as_deref()),
            _ => return false,
        };
        self.done(bus, id, &a.req, r);
        true
    }

    fn entry(&self, name: &str) -> Option<&overlay::Entry> {
        self.catalog.iter().find(|e| e.account.name == name)
    }

    /// Changes the overlay and keeps it; the state shows it at once, the
    /// service reloads the library side on the file (the accounts in use).
    fn edit_overlay(
        &mut self,
        acc: &str,
        f: impl FnOnce(&mut Overlay),
    ) -> Result<(), &'static str> {
        if self.entry(acc).is_none() {
            return Err("not_found");
        }
        self.write_overlay(f)
    }

    fn write_overlay(&mut self, f: impl FnOnce(&mut Overlay)) -> Result<(), &'static str> {
        let mut o = overlay::load(&self.overlay_path);
        f(&mut o);
        overlay::save(&self.overlay_path, &o).map_err(|e| {
            eprintln!("music: {}: {e}", self.overlay_path.display());
            "store"
        })?;
        let new = overlay::applied(&self.cfg, &o);
        if soft_change(&self.cfg, &new) {
            // A filter change: at once, in place.
            self.apply_soft(new);
        } else {
            // The service reloads the library side on the file.
            self.catalog = new.catalog;
        }
        Ok(())
    }

    fn library_mode(
        &mut self,
        acc: &str,
        library: Option<&str>,
        mode: Option<&str>,
    ) -> Result<(), &'static str> {
        let (Some(lib), Some(mode)) = (library, mode.and_then(LibraryMode::parse)) else {
            return Err("bad_request");
        };
        // The library's name: config entries may name it.
        let name = self
            .account_info
            .iter()
            .find(|i| i.name == acc)
            .and_then(|i| i.libraries.iter().find(|l| l.id == lib))
            .map(|l| l.name.clone())
            .ok_or("not_found")?;
        self.edit_overlay(acc, |o| o.set_library(acc, lib, &name, mode))
    }

    fn remove_account(&mut self, acc: &str) -> Result<(), &'static str> {
        match self.entry(acc).map(|e| e.origin) {
            None => Err("not_found"),
            // A config account goes from music.toml (Copy config shows it).
            Some(Origin::Config) => Err("in_config"),
            Some(Origin::App) => {
                let name = acc.to_string();
                self.write_overlay(|o| {
                    o.remove(&name);
                })?;
                let store = self.deps.secrets.clone();
                spectra_rt::spawn(async move {
                    let _ = crate::login::logout(&store, &name).await;
                });
                Ok(())
            }
        }
    }

    fn logout(&mut self, acc: &str) -> Result<(), &'static str> {
        if self.entry(acc).is_none() {
            return Err("not_found");
        }
        let (store, name, tx) = (self.deps.secrets.clone(), acc.to_string(), self.tx.clone());
        spectra_rt::spawn(async move {
            if let Err(e) = crate::login::logout(&store, &name).await {
                eprintln!("music: sign out of {name}: {e}");
            }
            let _ = tx.send(Msg::Reconnect);
        });
        Ok(())
    }

    fn signin_ctx(&self) -> signin::Ctx {
        signin::Ctx {
            transport: self.deps.transport.clone(),
            salt: self.deps.salt.clone(),
            secrets: self.deps.secrets.clone(),
        }
    }

    fn start_signin(
        &mut self,
        login: crate::login::Login,
        form: &MusicAccountForm,
        add: Option<overlay::Added>,
    ) {
        self.signin_gen += 1;
        let round = self.signin_gen;
        let (tx, tx2) = (self.tx.clone(), self.tx.clone());
        self.signin = Some(signin::start(
            login,
            form,
            self.signin_ctx(),
            round,
            add,
            move |url, redirect| {
                let _ = tx.send(Msg::SignInUrl {
                    round,
                    url,
                    redirect,
                });
            },
            move |r| {
                let _ = tx2.send(Msg::SignedIn { round, r });
            },
        ));
    }

    fn add_account(&mut self, form: Option<&MusicAccountForm>) -> Result<(), &'static str> {
        let form = form.ok_or("bad_request")?;
        let (login, added) = signin::for_new(form)?;
        // Taken names fail before anything reaches the keyring.
        Overlay::default().add_to(&self.cfg, added.clone())?;
        self.start_signin(login, form, Some(added));
        Ok(())
    }

    fn login_again(
        &mut self,
        acc: &str,
        form: Option<&MusicAccountForm>,
    ) -> Result<(), &'static str> {
        let a = self.entry(acc).ok_or("not_found")?.account.clone();
        let mut form = form.cloned().unwrap_or_default();
        if form.proxy_username.is_none() {
            form.proxy_username = a.proxy_username.clone();
        }
        let login = signin::for_existing(&a, &form)?;
        self.start_signin(login, &form, None);
        Ok(())
    }

    pub(super) fn on_signin_url(&mut self, round: u64, url: String, redirect: String) {
        if let Some(s) = self.signin.as_mut().filter(|s| s.round == round) {
            s.info.step = "browser".into();
            s.info.url = Some(url);
            s.info.redirect = Some(redirect);
        }
    }

    pub(super) fn on_signed_in(&mut self, round: u64, r: signin::Outcome) {
        let Some(s) = self.signin.as_mut().filter(|s| s.round == round) else {
            return;
        };
        match r {
            Err(k) => {
                eprintln!("music: sign-in of {} failed: {k}", s.info.account);
                s.info.step = "error".into();
                s.info.error = Some(k.into());
                s.info.url = None;
            }
            Ok(version) => {
                s.info.step = "done".into();
                s.info.url = None;
                s.info.server = version;
                eprintln!("music: {} signed in", s.info.account);
                if let Some(add) = s.add.take() {
                    // The service reloads with the new account.
                    let _ = self.write_overlay(|o| {
                        let _ = o.add(add);
                    });
                } else {
                    self.reconnect();
                }
            }
        }
    }

    /// Every account tried again now (a sign-in, a sign-out).
    pub(super) fn reconnect(&mut self) {
        self.refused_at = None;
        self.retry_at = None;
        self.failures = 0;
        if self.connecting {
            self.reconnect_after = true;
        } else {
            self.connect();
        }
    }
}
