//! `Abs` podcasts: the shows of every podcast library, a show with its
//! episodes (newest first), the newest episodes across shows.

use spectra_music_core::model::{PodcastEpisode, PodcastShow};
use spectra_rt::BoxFuture;

use super::{Abs, PAGE, libraries::tag, map, raw};
use crate::source::{Podcasts, Res, SourceError, SyncShow};
use crate::subsonic::encode;

/// A show's change marker: ABS bumps `updatedAt` when an episode comes
/// or goes; the episode count backs it up.
fn marker(i: &raw::Item) -> Option<String> {
    let at = i.updated_at?;
    Some(format!("{at}|{}", i.media.num_episodes.unwrap_or(0)))
}

impl Abs {
    /// Every show of the podcast libraries (minified pages).
    async fn listed_shows(&self) -> Res<Vec<SyncShow>> {
        let mut out = Vec::new();
        for lib in self.libraries_of("podcast").await? {
            let mut page = 0;
            loop {
                let p = self.page(&lib.id, PAGE, page).await?;
                let n = p.results.len() as u32;
                out.extend(p.results.iter().map(|i| {
                    let mut show = map::show(i);
                    (show.library, show.library_name) = tag(&lib);
                    SyncShow {
                        show,
                        changed: marker(i),
                    }
                }));
                if n < PAGE || out.len() > 100_000 {
                    break;
                }
                page += 1;
            }
        }
        Ok(out)
    }
}

impl Podcasts for Abs {
    fn shows(&self) -> BoxFuture<'_, Res<Vec<PodcastShow>>> {
        Box::pin(async move {
            Ok(self
                .listed_shows()
                .await?
                .into_iter()
                .map(|s| s.show)
                .collect())
        })
    }

    fn library_shows(&self) -> BoxFuture<'_, Res<Vec<SyncShow>>> {
        Box::pin(self.listed_shows())
    }

    fn show<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(PodcastShow, Vec<PodcastEpisode>)>> {
        Box::pin(async move {
            let i = self.item(id).await?;
            if !i.media_type.is_empty() && i.media_type != "podcast" {
                return Err(SourceError::NotFound);
            }
            let mut s = map::show(&i);
            s.library_name = self.library_name(&i.library_id).await?;
            let mut e: Vec<PodcastEpisode> = i
                .media
                .episodes
                .iter()
                .map(|e| map::episode(&i.id, &s, e))
                .collect();
            e.sort_by_key(|e| std::cmp::Reverse(e.published));
            Ok((s, e))
        })
    }

    fn recent_episodes(&self, count: u32) -> BoxFuture<'_, Res<Vec<PodcastEpisode>>> {
        Box::pin(async move {
            let mut out = Vec::new();
            for lib in self.libraries_of("podcast").await? {
                let r: raw::Recent = self
                    .get(
                        &format!("/api/libraries/{}/recent-episodes", encode(&lib.id)),
                        &[("limit", count.to_string()), ("page", "0".into())],
                    )
                    .await?;
                for e in &r.episodes {
                    let media = e.podcast.as_deref().cloned().unwrap_or_default();
                    let item = raw::Item {
                        id: e.library_item_id.clone(),
                        library_id: lib.id.clone(),
                        media_type: "podcast".into(),
                        media,
                        ..Default::default()
                    };
                    let mut s = map::show(&item);
                    s.library_name = Some(lib.name.clone());
                    out.push(map::episode(&item.id, &s, e));
                }
            }
            out.sort_by_key(|e| std::cmp::Reverse(e.published));
            out.truncate(count as usize);
            Ok(out)
        })
    }
}
