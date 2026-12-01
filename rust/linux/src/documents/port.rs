use std::rc::Rc;
use std::sync::Arc;

use opentranslate_core::types::documents::{
    DocumentPickResponse, DocumentStatus, DocumentTranslateRequest, DocumentTranslateResponse,
};
use opentranslate_core::{Core, CoreError};

use crate::bridge::AsyncBridge;

pub type StatusDone = Box<dyn FnOnce(Result<DocumentStatus, CoreError>)>;
pub type PickDone = Box<dyn FnOnce(Result<DocumentPickResponse, CoreError>)>;
pub type TranslateDone = Box<dyn FnOnce(Result<DocumentTranslateResponse, CoreError>)>;
pub type RevealDone = Box<dyn FnOnce(Result<String, CoreError>)>;

pub trait DocumentsPort {
    fn status(&self, done: StatusDone);
    fn select(&self, file_path: String, done: PickDone);
    fn drop_file(&self, file_path: String, done: PickDone);
    fn translate(&self, request: DocumentTranslateRequest, done: TranslateDone);
    fn reveal_target(&self, done: RevealDone);
}

pub struct CoreDocumentsPort {
    core: Arc<Core>,
    bridge: Rc<AsyncBridge>,
}

impl CoreDocumentsPort {
    #[must_use]
    pub fn new(core: Arc<Core>, bridge: Rc<AsyncBridge>) -> Self {
        Self { core, bridge }
    }
}

impl DocumentsPort for CoreDocumentsPort {
    fn status(&self, done: StatusDone) {
        let core = Arc::clone(&self.core);
        self.bridge
            .submit(async move { core.document_status().await }, done);
    }

    fn select(&self, file_path: String, done: PickDone) {
        let core = Arc::clone(&self.core);
        self.bridge
            .submit(async move { core.document_select(file_path).await }, done);
    }

    fn drop_file(&self, file_path: String, done: PickDone) {
        let core = Arc::clone(&self.core);
        self.bridge
            .submit(async move { core.document_drop(file_path).await }, done);
    }

    fn translate(&self, request: DocumentTranslateRequest, done: TranslateDone) {
        let core = Arc::clone(&self.core);
        self.bridge
            .submit(async move { core.document_translate(&request).await }, done);
    }

    fn reveal_target(&self, done: RevealDone) {
        let core = Arc::clone(&self.core);
        self.bridge
            .submit(async move { core.document_reveal_target() }, done);
    }
}
