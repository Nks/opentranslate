use std::rc::Rc;
use std::sync::Arc;

use opentranslate_core::types::history::{
    HistoryDeleteRequest, HistoryEntry, HistoryListRequest, HistorySearchRequest,
};
use opentranslate_core::{Core, CoreError};
use serde_json::json;

use crate::bridge::AsyncBridge;

pub type ListDone = Box<dyn FnOnce(Result<Vec<HistoryEntry>, CoreError>)>;
pub type MutationDone = Box<dyn FnOnce(Result<(), CoreError>)>;

pub trait HistoryPort {
    fn list(&self, done: ListDone);
    fn search(&self, query: String, done: ListDone);
    fn delete(&self, id: String, done: MutationDone);
    fn clear(&self, done: MutationDone);
}

pub struct CoreHistoryPort {
    core: Arc<Core>,
    bridge: Rc<AsyncBridge>,
}

impl CoreHistoryPort {
    #[must_use]
    pub fn new(core: Arc<Core>, bridge: Rc<AsyncBridge>) -> Self {
        Self { core, bridge }
    }
}

impl HistoryPort for CoreHistoryPort {
    fn list(&self, done: ListDone) {
        let core = Arc::clone(&self.core);
        let request = HistoryListRequest::default();
        self.bridge
            .submit(async move { core.history_list(&request) }, done);
    }

    fn search(&self, query: String, done: ListDone) {
        let core = Arc::clone(&self.core);
        let request = HistorySearchRequest {
            query: Some(json!(query)),
            limit: None,
        };
        self.bridge
            .submit(async move { core.history_search(&request) }, done);
    }

    fn delete(&self, id: String, done: MutationDone) {
        let core = Arc::clone(&self.core);
        let request = HistoryDeleteRequest {
            id: Some(json!(id)),
        };
        self.bridge
            .submit(async move { core.history_delete(&request) }, done);
    }

    fn clear(&self, done: MutationDone) {
        let core = Arc::clone(&self.core);
        self.bridge
            .submit(async move { core.history_clear() }, done);
    }
}
