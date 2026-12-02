//! A place written: the book's other series kept with their places.

use super::super::tests::server as base;
use super::*;
use crate::http::{Request, Response};
use crate::source::Audiobooks;
use crate::tests::fake_net::{fake_transport, json};

fn server(req: &Request) -> Response {
    let path = req.url.split('?').next().unwrap_or("");
    if req.method == Method::Get && path.ends_with("/api/items/k1") {
        return json(
            r#"{"id":"k1","libraryId":"lb1","mediaType":"book","media":{"metadata":{
            "title":"Die Känguru-Chroniken","series":[{"name":"Other","sequence":"7"},
            {"name":"Känguru-Chroniken","sequence":null}]}}}"#,
        );
    }
    if req.method == Method::Patch && path.ends_with("/api/items/k1/media") {
        return json(r#"{"updated":true}"#);
    }
    base(req)
}

#[spectra_rt::test]
async fn sets_this_series_and_keeps_the_others() {
    let (t, seen) = fake_transport(server);
    let a = Abs::new("https://abs.example.invalid", "fake-tok".into(), None, t).named("books");
    a.set_place("k1", "Känguru-Chroniken", "1").await.unwrap();
    let r = seen.lock().unwrap().last().cloned().unwrap();
    assert_eq!(r.method, Method::Patch);
    assert!(r.url.ends_with("/api/items/k1/media"));
    let b: serde_json::Value = serde_json::from_slice(r.body.as_deref().unwrap()).unwrap();
    assert_eq!(
        b,
        serde_json::json!({"metadata": {"series": [
            {"name": "Other", "sequence": "7"},
            {"name": "Känguru-Chroniken", "sequence": "1"}
        ]}})
    );
}
