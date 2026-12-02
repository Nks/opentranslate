use std::collections::VecDeque;
use std::future::Future;
use std::sync::Arc;

use atspi::proxy::accessible::AccessibleProxy;
use atspi::zbus::Connection;
use tokio::sync::Semaphore;
use tokio::task::AbortHandle;
use tokio::task::JoinHandle;

use crate::node::{Node, inspect, walk_children};
use crate::timeouts;

pub(crate) const WALK_CONCURRENCY: usize = 8;

pub(crate) trait WalkProbe: Send + Sync + 'static {
    type Item: Clone + Send + 'static;

    fn read(
        &self,
        item: &Self::Item,
    ) -> impl Future<Output = (Option<Node>, Vec<Self::Item>)> + Send;
}

pub(crate) struct AtspiProbe {
    bus: &'static Connection,
}

impl WalkProbe for AtspiProbe {
    type Item = AccessibleProxy<'static>;

    async fn read(&self, item: &Self::Item) -> (Option<Node>, Vec<Self::Item>) {
        let inspected = inspect(item).await.ok();
        let children = walk_children(item, self.bus).await;
        (inspected, children)
    }
}

pub(crate) type AtspiWalk = TreeWalk<AtspiProbe>;

type ReadOutcome<P> = (
    <P as WalkProbe>::Item,
    Option<Node>,
    Vec<<P as WalkProbe>::Item>,
);

pub(crate) struct WalkNode<P: WalkProbe> {
    pub(crate) inspected: Node,
    pub(crate) proxy: P::Item,
    children: Vec<P::Item>,
}

pub(crate) struct TreeWalk<P: WalkProbe> {
    probe: Arc<P>,
    semaphore: Arc<Semaphore>,
    queue: VecDeque<P::Item>,
    in_flight: VecDeque<JoinHandle<ReadOutcome<P>>>,
    aborts: VecDeque<AbortHandle>,
    visited: usize,
}

impl TreeWalk<AtspiProbe> {
    pub(crate) fn new(root: &AccessibleProxy<'static>, bus: &'static Connection) -> Self {
        Self::with_probe(Arc::new(AtspiProbe { bus }), vec![root.clone()])
    }

    pub(crate) fn from_children(
        children: Vec<AccessibleProxy<'static>>,
        bus: &'static Connection,
    ) -> Self {
        Self::with_probe(Arc::new(AtspiProbe { bus }), children)
    }
}

impl<P: WalkProbe> TreeWalk<P> {
    pub(crate) fn with_probe(probe: Arc<P>, roots: Vec<P::Item>) -> Self {
        Self {
            probe,
            semaphore: Arc::new(Semaphore::new(WALK_CONCURRENCY)),
            queue: roots.into_iter().collect(),
            in_flight: VecDeque::new(),
            aborts: VecDeque::new(),
            visited: 0,
        }
    }

    pub(crate) fn expand(&mut self, node: &WalkNode<P>) {
        self.queue.extend(node.children.iter().cloned());
    }

    pub(crate) async fn next(&mut self) -> Option<WalkNode<P>> {
        loop {
            self.spawn_queued();
            let handoff = self.in_flight.pop_front()?;
            self.visited += 1;
            if self.visited > timeouts::TREE_NODE_LIMIT {
                return None;
            }
            let outcome = handoff.await;
            self.aborts.pop_front();
            match outcome {
                Ok((proxy, Some(inspected), children)) => {
                    return Some(WalkNode {
                        inspected,
                        proxy,
                        children,
                    });
                }
                Ok((_proxy, None, children)) => {
                    self.queue.extend(children);
                }
                Err(_) => {}
            }
        }
    }

    fn spawn_queued(&mut self) {
        while let Some(item) = self.queue.pop_front() {
            let Ok(permit) = Arc::clone(&self.semaphore).try_acquire_owned() else {
                self.queue.push_front(item);
                return;
            };
            let probe = Arc::clone(&self.probe);
            let handle = tokio::spawn(async move {
                let _permit = permit;
                let (inspected, children) = probe.read(&item).await;
                (item, inspected, children)
            });
            self.aborts.push_back(handle.abort_handle());
            self.in_flight.push_back(handle);
        }
    }
}

impl<P: WalkProbe> Drop for TreeWalk<P> {
    fn drop(&mut self) {
        for abort in self.aborts.drain(..) {
            abort.abort();
        }
    }
}

#[cfg(test)]
#[path = "walk_tests.rs"]
mod tests;
