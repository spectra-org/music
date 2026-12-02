use super::ids::{Scope, account_of, scope, split};
use super::*;
use crate::model::{MediaKind, MediaProgress, PodcastEpisode};

#[test]
fn ids_scope_and_split() {
    assert_eq!(scope("home", "al-1"), "home:al-1");
    assert_eq!(split("home:al-1"), Some(("home", "al-1")));
    // The server's id may hold a colon; the account never does.
    assert_eq!(split("home:a:b"), Some(("home", "a:b")));
    assert_eq!(split("al-1"), None);
    assert_eq!(split(":x"), None);
    assert_eq!(split("a b:x"), None);
    assert_eq!(account_of("work:1"), "work");
    assert_eq!(account_of("1"), "");
}

#[test]
fn scope_resolves_old_ids_to_the_default_account() {
    let s = Scope::new(["home", "work"]);
    assert_eq!(s.resolve("work:7"), Some(("work", "7")));
    assert_eq!(s.resolve("7"), Some(("home", "7")));
    // An unknown prefix is part of an old id.
    assert_eq!(s.resolve("x:7"), Some(("home", "x:7")));
    assert_eq!(s.normalize("7"), "home:7");
    assert_eq!(s.normalize("work:7"), "work:7");
    assert!(s.is_scoped("home:1") && !s.is_scoped("1"));
    assert_eq!(Scope::default().resolve("7"), None);
    assert_eq!(Scope::default().normalize("7"), "7");
}

#[test]
fn capabilities_sorted_and_named() {
    let c = Capabilities::new(
        &[MediaKind::Music, MediaKind::Music],
        &[Feature::Star, Feature::Search, Feature::Star],
    );
    assert!(c.serves(MediaKind::Music) && !c.serves(MediaKind::Podcast));
    assert!(c.has(Feature::Star) && !c.has(Feature::ProgressSync));
    assert_eq!(c.kind_names(), ["music"]);
    assert_eq!(c.feature_names(), ["search", "star"]);
    assert_eq!(Feature::ALL.map(Feature::as_str).len(), Feature::ALL.len());
}

/// A provider with only an audiobook-like shape: everything else `None`.
struct Books(Identity);

impl Provider for Books {
    fn identity(&self) -> &Identity {
        &self.0
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::new(&[MediaKind::Audiobook], &[Feature::ProgressSync])
    }
    fn ping(&self) -> BoxFuture<'_, Res<ServerInfo>> {
        Box::pin(async {
            Ok(ServerInfo {
                version: None,
                open_subsonic: false,
            })
        })
    }
}

#[test]
fn a_provider_offers_only_its_parts() {
    let b = Books(Identity {
        account: "abs".into(),
        kind: ProviderKind::Subsonic,
    });
    assert!(b.music().is_none() && b.stars().is_none() && b.streams().is_none());
    assert_eq!(b.identity().account, "abs");
}

#[test]
fn episode_states() {
    let mut e = PodcastEpisode::default();
    assert_eq!(e.state(), "new");
    e.progress = Some(MediaProgress {
        position: 10.0,
        duration: 100.0,
        ..Default::default()
    });
    assert_eq!(e.state(), "in_progress");
    assert!((e.progress.as_ref().unwrap().fraction() - 0.1).abs() < 1e-9);
    e.progress.as_mut().unwrap().finished = true;
    assert_eq!(e.state(), "played");
}
