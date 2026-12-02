//! Series orders set by hand: the
//! `music` action `series_order` (`id` = the series key: its id, or
//! `name:<name>`; `items` = its book ids in the wanted order, none: back
//! to the inferred order), kept in `music/series-order.json` and handed to
//! the store; `series_save` (`id` = the key) writes that order to the
//! server as places 1, 2, 3 … (only on request; ABS: the book's series
//! list with this one's sequence).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::*;
use crate::source::Audiobooks;

#[derive(Serialize, Deserialize, Debug, Default, PartialEq)]
#[serde(default)]
struct Saved {
    /// Series key → book ids in order.
    series: BTreeMap<String, Vec<String>>,
}

pub(super) fn load(path: &Path) -> HashMap<String, Vec<String>> {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Saved>(&b).ok())
        .unwrap_or_default()
        .series
        .into_iter()
        .collect()
}

fn save(path: &Path, o: &HashMap<String, Vec<String>>) {
    let s = Saved {
        series: o.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
    };
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let body = serde_json::to_string(&s).unwrap_or_default();
    if let Err(e) = spectra_servicekit::fsutil::write_atomic(path, &body) {
        eprintln!("music: series-order.json: {e}");
    }
}

/// A key and its book ids, checked.
fn checked(key: Option<&str>, items: &[String]) -> Result<(String, Vec<String>), &'static str> {
    let key = key.filter(|k| !k.is_empty() && k.len() <= 512);
    let ok = items.len() <= 2000 && items.iter().all(|i| !i.is_empty() && i.len() <= 512);
    match key {
        Some(k) if ok => Ok((k.to_string(), items.to_vec())),
        _ => Err("bad_request"),
    }
}

impl Worker {
    /// `series_order`.
    pub(super) fn set_series_order(
        &mut self,
        key: Option<&str>,
        items: &[String],
    ) -> Result<(), &'static str> {
        let (key, items) = checked(key, items)?;
        let mut o = load(&self.series_order_path);
        if items.is_empty() {
            o.remove(&key);
        } else {
            o.insert(key, items);
        }
        save(&self.series_order_path, &o);
        self.lib
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .set_series_orders(o);
        self.spoken_rev += 1;
        Ok(())
    }

    /// `series_save`: the series' books (in their order now, by hand or
    /// not) as places 1, 2, 3 … on the server; then a sync.
    pub(super) fn save_series(&mut self, bus: &Bus, id: u64, a: MusicActionReq) {
        let Some(key) = a.id.clone().filter(|k| !k.is_empty()) else {
            return self.done(bus, id, &a.req, Err("bad_request"));
        };
        let found = {
            let l = self.lib.lock().unwrap_or_else(|e| e.into_inner());
            match key.strip_prefix("name:") {
                Some(n) => l.series_named(n),
                None => l.series_detail(&key),
            }
        };
        let Some((s, books)) = found else {
            return self.done(bus, id, &a.req, Err("not_found"));
        };
        self.kick();
        let Some(src) = self.source.clone() else {
            return self.done(bus, id, &a.req, Err(self.unavailable()));
        };
        let (tx, req) = (self.tx.clone(), a.req.clone());
        let ids: Vec<String> = books.into_iter().map(|b| b.id).collect();
        spectra_rt::spawn(async move {
            let mut r = Ok(());
            for (i, b) in ids.iter().enumerate() {
                r = src.set_place(b, &s.name, &(i + 1).to_string()).await;
                if r.is_err() {
                    break;
                }
            }
            let _ = tx.send(Msg::SeriesSaved {
                id,
                req,
                r: r.map_err(Fail::from),
            });
        });
    }

    pub(super) fn on_series_saved(
        &mut self,
        bus: &Bus,
        id: u64,
        req: Option<String>,
        r: Result<(), Fail>,
    ) {
        if let Err(f) = r {
            self.request_failed(&f);
            return self.done(bus, id, &req, Err(f.kind()));
        }
        self.want_sync(true);
        self.done(bus, id, &req, Ok(()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_and_read_back() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("music/series-order.json");
        assert!(load(&p).is_empty());
        let mut o = HashMap::new();
        o.insert(
            "abs:se1".to_string(),
            vec!["abs:b2".to_string(), "abs:b1".to_string()],
        );
        save(&p, &o);
        assert_eq!(load(&p), o);
        assert_eq!(checked(Some(""), &[]), Err("bad_request"));
        assert_eq!(checked(None, &[]), Err("bad_request"));
        assert_eq!(checked(Some("k"), &[String::new()]), Err("bad_request"));
        assert!(checked(Some("k"), &[]).is_ok());
    }
}
