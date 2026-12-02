//! Requests of a sync side by side: at most `jobs` at once (a small
//! limit, so the server is not flooded), results in the items' order.

use std::future::Future;

use spectra_rt::JoinSet;

/// `f` on every item, at most `jobs` running; a task that died is
/// `None`.
pub(super) async fn in_parallel<T, R, F, Fut>(items: Vec<T>, jobs: usize, f: F) -> Vec<Option<R>>
where
    T: Send + 'static,
    R: Send + 'static,
    F: Fn(T) -> Fut,
    Fut: Future<Output = R> + Send + 'static,
{
    let n = items.len();
    let mut out: Vec<Option<R>> = (0..n).map(|_| None).collect();
    let mut set = JoinSet::new();
    let mut items = items.into_iter().enumerate();
    let mut spawn = |set: &mut JoinSet<(usize, R)>| {
        if let Some((i, it)) = items.next() {
            let fut = f(it);
            set.spawn(async move { (i, fut.await) });
        }
    };
    for _ in 0..jobs.max(1) {
        spawn(&mut set);
    }
    while let Some(r) = set.join_next().await {
        if let Ok((i, v)) = r {
            out[i] = Some(v);
        }
        spawn(&mut set);
    }
    out
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::*;

    #[spectra_rt::test]
    async fn in_order_and_never_more_than_jobs_at_once() {
        let (now, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let items: Vec<u64> = (0..12).collect();
        let r = in_parallel(items, 3, |i| {
            let (now, most) = (now.clone(), most.clone());
            async move {
                let n = now.fetch_add(1, Ordering::SeqCst) + 1;
                most.fetch_max(n, Ordering::SeqCst);
                spectra_rt::time::sleep(Duration::from_millis(12 - i)).await;
                now.fetch_sub(1, Ordering::SeqCst);
                i * 2
            }
        })
        .await;
        assert_eq!(r, (0..12).map(|i| Some(i * 2)).collect::<Vec<_>>());
        assert_eq!(most.load(Ordering::SeqCst), 3);
    }
}
