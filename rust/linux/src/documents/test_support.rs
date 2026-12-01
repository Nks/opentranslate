use std::cell::RefCell;
use std::rc::Rc;

use opentranslate_core::types::documents::{
    DocumentPickResponse, DocumentStatus, DocumentTranslateRequest, DocumentTranslateResponse,
};
use opentranslate_core::{CoreError, ErrorParts, FormattedError};

use super::flow::{DocumentsHost, DocumentsSession};
use super::port::{DocumentsPort, PickDone, RevealDone, StatusDone, TranslateDone};
use super::reveal::FolderRevealer;
use super::state::DocumentsState;

#[must_use]
pub fn app_error(message: &str) -> CoreError {
    CoreError::InternalAppError(ErrorParts::app("AppError", message))
}

#[must_use]
pub fn status(supported: bool, formats: &[&str], message: &str) -> DocumentStatus {
    DocumentStatus {
        supported,
        formats: formats.iter().map(|format| (*format).to_owned()).collect(),
        message: message.to_owned(),
    }
}

#[must_use]
pub fn pick(file_path: &str, file_name: &str, extension: &str) -> DocumentPickResponse {
    DocumentPickResponse {
        file_path: file_path.to_owned(),
        file_name: file_name.to_owned(),
        extension: extension.to_owned(),
    }
}

#[must_use]
pub fn translate_response(output_path: &str) -> DocumentTranslateResponse {
    DocumentTranslateResponse {
        output_path: output_path.to_owned(),
        provider: "libretranslate".to_owned(),
    }
}

#[must_use]
pub fn formatted(short: &str, category: &str) -> FormattedError {
    FormattedError {
        short: short.to_owned(),
        detail: short.to_owned(),
        category: category.to_owned(),
    }
}

#[derive(Default)]
pub struct FakeDocumentsPort {
    pub status_outcomes: RefCell<Vec<Result<DocumentStatus, CoreError>>>,
    pub select_outcomes: RefCell<Vec<Result<DocumentPickResponse, CoreError>>>,
    pub drop_outcomes: RefCell<Vec<Result<DocumentPickResponse, CoreError>>>,
    pub translate_outcomes: RefCell<Vec<Result<DocumentTranslateResponse, CoreError>>>,
    pub reveal_outcomes: RefCell<Vec<Result<String, CoreError>>>,
    pub selects: RefCell<Vec<String>>,
    pub drops: RefCell<Vec<String>>,
    pub translate_requests: RefCell<Vec<DocumentTranslateRequest>>,
}

fn take<T>(queue: &RefCell<Vec<Result<T, CoreError>>>) -> Result<T, CoreError> {
    let mut pending = queue.borrow_mut();
    if pending.is_empty() {
        return Err(app_error("fake port exhausted"));
    }
    pending.remove(0)
}

impl DocumentsPort for FakeDocumentsPort {
    fn status(&self, done: StatusDone) {
        done(take(&self.status_outcomes));
    }

    fn select(&self, file_path: String, done: PickDone) {
        self.selects.borrow_mut().push(file_path);
        done(take(&self.select_outcomes));
    }

    fn drop_file(&self, file_path: String, done: PickDone) {
        self.drops.borrow_mut().push(file_path);
        done(take(&self.drop_outcomes));
    }

    fn translate(&self, request: DocumentTranslateRequest, done: TranslateDone) {
        self.translate_requests.borrow_mut().push(request);
        done(take(&self.translate_outcomes));
    }

    fn reveal_target(&self, done: RevealDone) {
        done(take(&self.reveal_outcomes));
    }
}

#[derive(Default)]
pub struct FakeRevealer {
    pub revealed: RefCell<Vec<String>>,
    pub fail_with: RefCell<Option<String>>,
}

impl FolderRevealer for FakeRevealer {
    fn reveal_folder(&self, file_path: &str) -> Result<(), String> {
        let failure = self.fail_with.borrow().clone();
        if let Some(message) = failure {
            return Err(message);
        }
        self.revealed.borrow_mut().push(file_path.to_owned());
        Ok(())
    }
}

#[derive(Default)]
pub struct RecordingHost {
    pub renders: RefCell<usize>,
    pub failures: RefCell<Vec<String>>,
}

impl DocumentsHost for RecordingHost {
    fn render(&self) {
        *self.renders.borrow_mut() += 1;
    }

    fn toast_failure(&self, description: &str) {
        self.failures.borrow_mut().push(description.to_owned());
    }
}

pub struct Harness {
    pub session: Rc<DocumentsSession>,
    pub state: Rc<RefCell<DocumentsState>>,
    pub host: Rc<RecordingHost>,
    pub port: Rc<FakeDocumentsPort>,
    pub revealer: Rc<FakeRevealer>,
}

#[must_use]
pub fn harness(port: FakeDocumentsPort) -> Harness {
    harness_with(port, DocumentsState::initial())
}

#[must_use]
pub fn harness_with(port: FakeDocumentsPort, state: DocumentsState) -> Harness {
    let revealer = Rc::new(FakeRevealer::default());
    harness_with_revealer(port, revealer, state)
}

#[must_use]
pub fn harness_with_revealer(
    port: FakeDocumentsPort,
    revealer: Rc<FakeRevealer>,
    state: DocumentsState,
) -> Harness {
    let state = Rc::new(RefCell::new(state));
    let host = Rc::new(RecordingHost::default());
    let port = Rc::new(port);
    let session = DocumentsSession::new(
        Rc::clone(&port) as Rc<dyn DocumentsPort>,
        revealer.clone() as Rc<dyn FolderRevealer>,
        Rc::clone(&state),
        Rc::clone(&host) as Rc<dyn DocumentsHost>,
    );
    Harness {
        session,
        state,
        host,
        port,
        revealer,
    }
}
