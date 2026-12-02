//! One library sync: every account in scope in turn. Incremental by
//! default (only what changed is fetched); a full one (asked for, or
//! the account's last full one a day old) fetches every album's and
//! show's tracks again.

use super::super::*;
use super::with_lib;

/// A sync fetches everything again when an account's last full one is
/// older than this: catches what change markers miss (a tag edit on an
/// album without art, an episode edited in place).
const FULL_EVERY_MS: u64 = 24 * 3600 * 1000;

pub(in crate::run) async fn sync(
    fleet: Arc<Fleet>,
    names: Vec<String>,
    scope: Vec<String>,
    lib: Arc<Mutex<Library>>,
    refetch: bool,
    clock: Clock,
    tx: UnboundedSender<Msg>,
) -> Result<Stats, Fail> {
    with_lib(&lib, move |l| l.keep_accounts(&names)).await?;
    // One that fails leaves the others' sync.
    let mut first: Option<Fail> = None;
    for m in fleet.members() {
        let account = m.account().to_string();
        if !scope.contains(&account) {
            continue;
        }
        let started = clock();
        let acc = account.clone();
        let last_full = with_lib(&lib, move |l| Ok(l.account_full(&acc))).await?;
        let full = refetch || last_full.is_none_or(|t| started.saturating_sub(t) >= FULL_EVERY_MS);
        let r = if m.music().is_some() {
            super::music::sync_music(m.clone(), lib.clone(), full, tx.clone()).await
        } else if m.audiobooks().is_some() || m.podcasts().is_some() {
            let _ = tx.send(Msg::AccountSync {
                account: account.clone(),
                phase: "items",
                done: 0,
                total: 0,
            });
            super::spoken::sync_spoken(m.clone(), lib.clone(), full).await
        } else {
            continue;
        };
        let r = match r {
            Ok(last_scan) => {
                let (acc, at) = (account.clone(), clock());
                with_lib(&lib, move |l| {
                    l.finish_sync(&acc, at, last_scan.as_deref())?;
                    if full {
                        l.set_account_full(&acc, started)?;
                    }
                    Ok(())
                })
                .await
            }
            Err(e) => Err(e),
        };
        let took_ms = clock().saturating_sub(started);
        eprintln!(
            "music: sync of {account}: {} in {took_ms} ms",
            if full { "full" } else { "changes" }
        );
        let _ = tx.send(Msg::AccountSynced {
            account: account.clone(),
            took_ms,
            r: r.as_ref().map(|_| ()).map_err(Fail::kind),
        });
        if let Err(e) = r {
            eprintln!("music: sync of {account}: {}", e.kind());
            first.get_or_insert(e);
        }
    }
    match first {
        Some(e) => Err(e),
        None => Ok(lib.lock().unwrap_or_else(|e| e.into_inner()).stats()),
    }
}
