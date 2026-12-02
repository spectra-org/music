//! A book's place in a series written to ABS (only when the listener asks,
//! "Save to Audiobookshelf").
//! ABS replaces a book's series list as a whole
//! (`PATCH /api/items/:id/media` `{"metadata":{"series":[{name,sequence}]}}`;
//! a series left out is removed), so the book's other series go along with
//! their places unchanged.

use serde_json::json;

use super::Abs;
use crate::http::Method;
use crate::source::Res;
use crate::subsonic::encode;

impl Abs {
    pub(super) async fn put_place(&self, id: &str, series: &str, place: &str) -> Res<()> {
        let i = self.item(id).await?;
        let mut list: Vec<serde_json::Value> = Vec::new();
        let mut found = false;
        for s in &i.media.metadata.series {
            let seq = if s.name.eq_ignore_ascii_case(series) {
                found = true;
                Some(place.to_string())
            } else {
                s.sequence.clone()
            };
            list.push(json!({"name": s.name, "sequence": seq}));
        }
        if !found {
            list.push(json!({"name": series, "sequence": place}));
        }
        let body = json!({"metadata": {"series": list}});
        self.send(
            Method::Patch,
            &format!("/api/items/{}/media", encode(id)),
            &[],
            Some(body),
        )
        .await
        .map(|_| ())
    }
}

#[cfg(test)]
mod tests;
