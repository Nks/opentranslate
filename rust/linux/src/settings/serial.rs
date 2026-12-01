use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

type QueuedWrite = Box<dyn FnOnce(Rc<SerialQueue>)>;

pub struct SerialQueue {
    running: Cell<bool>,
    pending: RefCell<VecDeque<QueuedWrite>>,
}

impl SerialQueue {
    #[must_use]
    pub fn new() -> Rc<Self> {
        Rc::new(Self {
            running: Cell::new(false),
            pending: RefCell::new(VecDeque::new()),
        })
    }

    pub fn submit<F>(self: &Rc<Self>, job: F)
    where
        F: FnOnce(Rc<SerialQueue>) + 'static,
    {
        let queued: QueuedWrite = Box::new(job);
        if self.running.replace(true) {
            self.pending.borrow_mut().push_back(queued);
            return;
        }
        queued(Rc::clone(self));
    }

    pub fn finished(self: &Rc<Self>) {
        let next = self.pending.borrow_mut().pop_front();
        match next {
            Some(job) => job(Rc::clone(self)),
            None => self.running.set(false),
        }
    }
}

#[cfg(test)]
#[path = "serial_tests.rs"]
mod tests;
