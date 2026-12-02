use crate::node::Node;
use crate::walk::{TreeWalk, WalkProbe};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

struct CancellingProbe {
    started: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
}

struct CancelSignal(Arc<AtomicBool>);

impl Drop for CancelSignal {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

impl WalkProbe for CancellingProbe {
    type Item = usize;

    async fn read(&self, _item: &Self::Item) -> (Option<Node>, Vec<Self::Item>) {
        let _signal = CancelSignal(Arc::clone(&self.cancelled));
        self.started.store(true, Ordering::SeqCst);
        std::future::pending::<()>().await;
        (None, Vec::new())
    }
}

#[tokio::test]
async fn dropping_the_walk_aborts_the_read_it_is_awaiting() {
    let started = Arc::new(AtomicBool::new(false));
    let cancelled = Arc::new(AtomicBool::new(false));
    let probe = Arc::new(CancellingProbe {
        started: Arc::clone(&started),
        cancelled: Arc::clone(&cancelled),
    });
    let walker = tokio::spawn(async move {
        let mut walk = TreeWalk::with_probe(probe, vec![0]);
        walk.next().await;
    });
    let mut waits = 0;
    while !started.load(Ordering::SeqCst) && waits < 10_000 {
        tokio::task::yield_now().await;
        waits += 1;
    }
    assert!(
        started.load(Ordering::SeqCst),
        "the fake read never started"
    );
    walker.abort();
    let mut waits = 0;
    while !cancelled.load(Ordering::SeqCst) && waits < 10_000 {
        tokio::task::yield_now().await;
        waits += 1;
    }
    assert!(
        cancelled.load(Ordering::SeqCst),
        "the in-flight read must be aborted when the walk is dropped"
    );
}
