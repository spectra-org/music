//! Fake networking: no network at all, or a fake transport that records
//! requests (for the Subsonic adapter), plus a client and secret store on it.

use super::*;

pub(super) fn no_net() -> Transport {
    Arc::new(|_| Box::pin(async { Err(NetError::Network("no network in tests")) }))
}

pub(crate) type Seen = Arc<Mutex<Vec<Request>>>;

pub(crate) fn fake_transport(
    reply: impl Fn(&Request) -> Response + Send + Sync + 'static,
) -> (Transport, Seen) {
    let seen: Seen = Arc::default();
    let s = seen.clone();
    let reply = Arc::new(reply);
    let t: Transport = Arc::new(move |req: Request| {
        let (s, reply) = (s.clone(), reply.clone());
        Box::pin(async move {
            let r = reply(&req);
            s.lock().unwrap().push(req);
            Ok(r)
        })
    });
    (t, seen)
}

pub(crate) fn json(body: &str) -> Response {
    Response {
        status: 200,
        content_type: Some("application/json".into()),
        body: body.as_bytes().to_vec(),
        ..Default::default()
    }
}

pub(super) async fn client(
    extra: &str,
    store: FakeStore,
    t: Transport,
) -> Result<crate::subsonic::Subsonic, spectra_secret::PasswordError> {
    let c: Config = toml::from_str(&format!(
        "[[accounts]]\nname = \"home\"\nurl = \"https://music.example.invalid/\"\nusername = \"me\"\n{extra}"
    ))
    .unwrap();
    c.validate().unwrap();
    let store: Arc<dyn SecretStore> = Arc::new(store);
    crate::run::open(&c.accounts[0], &store, t, Arc::new(|| "c19b2d".into())).await
}

pub(super) fn store(items: &[(&str, &str)]) -> FakeStore {
    let s = FakeStore::default();
    for (k, v) in items {
        s.items.lock().unwrap().insert(k.to_string(), v.to_string());
    }
    s
}
