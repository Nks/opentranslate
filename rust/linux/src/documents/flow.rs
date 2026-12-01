use std::cell::RefCell;
use std::rc::Rc;

use opentranslate_core::types::documents::{DocumentPickResponse, DocumentTranslateRequest};
use opentranslate_core::{CoreError, Thrown, format_error_message};

use super::copy;
use super::port::{DocumentsPort, PickDone, RevealDone, StatusDone, TranslateDone};
use super::reveal::FolderRevealer;
use super::state::{DocumentsState, DroppedItem, selection_error, text_error};

pub trait DocumentsHost {
    fn render(&self);
    fn toast_failure(&self, description: &str);
}

pub struct DocumentsSession {
    pub port: Rc<dyn DocumentsPort>,
    pub revealer: Rc<dyn FolderRevealer>,
    pub state: Rc<RefCell<DocumentsState>>,
    pub host: Rc<dyn DocumentsHost>,
}

impl DocumentsSession {
    #[must_use]
    pub fn new(
        port: Rc<dyn DocumentsPort>,
        revealer: Rc<dyn FolderRevealer>,
        state: Rc<RefCell<DocumentsState>>,
        host: Rc<dyn DocumentsHost>,
    ) -> Rc<Self> {
        Rc::new(Self {
            port,
            revealer,
            state,
            host,
        })
    }

    pub fn check_support(self: &Rc<Self>) {
        self.state.borrow_mut().checking = true;
        self.state.borrow_mut().status_error = None;
        self.host.render();
        let session = Rc::clone(self);
        let done: StatusDone = Box::new(move |outcome| {
            let mut toast_text = None;
            {
                let mut state = session.state.borrow_mut();
                match outcome {
                    Ok(status) => state.status = Some(status),
                    Err(error) => {
                        state.status = None;
                        let formatted = format_error_message(Thrown::Core(&error));
                        toast_text = Some(formatted.detail.clone());
                        state.status_error = Some(formatted);
                    }
                }
                state.checking = false;
            }
            if let Some(text) = toast_text {
                session.host.toast_failure(&text);
            }
            session.host.render();
        });
        self.port.status(done);
    }

    pub fn provider_changed(self: &Rc<Self>) {
        self.state.borrow_mut().reset_document_state();
        self.check_support();
    }

    pub fn pick(self: &Rc<Self>, file_path: String) {
        if self.state.borrow().translating {
            return;
        }
        let session = Rc::clone(self);
        let done: PickDone = Box::new(move |outcome| session.finish_select(outcome));
        self.port.select(file_path, done);
    }

    pub fn drop(self: &Rc<Self>, items: Vec<DroppedItem>) {
        if self.state.borrow().translating {
            return;
        }
        if !self.state.borrow().supported() {
            let message = self.state.borrow().status_message();
            self.state.borrow_mut().error = Some(selection_error(&message));
            self.host.render();
            return;
        }
        let single = if items.len() == 1 {
            items.into_iter().next()
        } else {
            None
        };
        match single {
            None => {
                self.state.borrow_mut().error = Some(selection_error(copy::DROP_ONE_FILE));
                self.host.render();
            }
            Some(DroppedItem::NotAFile) => {
                self.state.borrow_mut().error = Some(selection_error(copy::DROP_NOT_A_FILE));
                self.host.render();
            }
            Some(DroppedItem::File(path)) => {
                let session = Rc::clone(self);
                let done: PickDone = Box::new(move |outcome| session.finish_select(outcome));
                self.port.drop_file(path, done);
            }
        }
    }

    fn finish_select(self: &Rc<Self>, outcome: Result<DocumentPickResponse, CoreError>) {
        {
            let mut state = self.state.borrow_mut();
            match outcome {
                Ok(picked) => {
                    state.selection = Some(picked);
                    state.output_path = None;
                    state.error = None;
                }
                Err(error) => state.error = Some(format_error_message(Thrown::Core(&error))),
            }
        }
        self.host.render();
    }

    pub fn translate(self: &Rc<Self>, request: DocumentTranslateRequest) {
        {
            let state = self.state.borrow();
            if state.translating || !state.can_translate(Some(&request.target_language)) {
                return;
            }
        }
        {
            let mut state = self.state.borrow_mut();
            state.translating = true;
            state.error = None;
            state.output_path = None;
        }
        self.host.render();
        let session = Rc::clone(self);
        let done: TranslateDone = Box::new(move |outcome| {
            {
                let mut state = session.state.borrow_mut();
                match outcome {
                    Ok(result) => state.output_path = Some(result.output_path),
                    Err(error) => {
                        state.error = Some(format_error_message(Thrown::Core(&error)));
                    }
                }
                state.translating = false;
            }
            session.host.render();
        });
        self.port.translate(request, done);
    }

    pub fn reveal(self: &Rc<Self>) {
        let session = Rc::clone(self);
        let revealer = Rc::clone(&self.revealer);
        let done: RevealDone = Box::new(move |outcome| {
            let shown = match outcome {
                Ok(path) => revealer
                    .reveal_folder(&path)
                    .map_err(|message| text_error(&message)),
                Err(error) => Err(format_error_message(Thrown::Core(&error))),
            };
            if let Err(failure) = shown {
                session.state.borrow_mut().error = Some(failure);
            }
            session.host.render();
        });
        self.port.reveal_target(done);
    }

    pub fn clear_error(&self) {
        self.state.borrow_mut().error = None;
    }
}

#[cfg(test)]
#[path = "flow_tests.rs"]
mod tests;
