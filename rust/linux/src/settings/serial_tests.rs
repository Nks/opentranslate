use std::cell::RefCell;
use std::rc::Rc;

use super::SerialQueue;

type Completion = Box<dyn FnOnce()>;
type Completions = Rc<RefCell<Vec<Completion>>>;

#[test]
fn writes_run_one_at_a_time_in_submission_order() {
    let queue = SerialQueue::new();
    let log = Rc::new(RefCell::new(Vec::<String>::new()));
    let completions: Completions = Rc::new(RefCell::new(Vec::new()));
    for letter in ["a", "b", "c"] {
        let log = Rc::clone(&log);
        let completions = Rc::clone(&completions);
        queue.submit(move |queue| {
            log.borrow_mut().push(format!("start-{letter}"));
            completions.borrow_mut().push(Box::new(move || {
                log.borrow_mut().push(format!("done-{letter}"));
                queue.finished();
            }));
        });
    }
    assert_eq!(log.borrow().as_slice(), ["start-a"]);
    while let Some(done) = completion_head(&completions) {
        done();
    }
    assert_eq!(
        log.borrow().as_slice(),
        [
            "start-a", "done-a", "start-b", "done-b", "start-c", "done-c"
        ]
    );
    let log_after_idle = Rc::clone(&log);
    queue.submit(move |queue| {
        log_after_idle.borrow_mut().push("start-d".to_owned());
        queue.finished();
    });
    assert_eq!(log.borrow().last().map(String::as_str), Some("start-d"));
}

fn completion_head(completions: &Completions) -> Option<Completion> {
    let mut pending = completions.borrow_mut();
    if pending.is_empty() {
        return None;
    }
    Some(pending.remove(0))
}

#[test]
fn the_last_keystroke_wins_when_a_fake_core_completes_late() {
    let queue = SerialQueue::new();
    let stored = Rc::new(std::cell::Cell::new(0_i32));
    let completions: Completions = Rc::new(RefCell::new(Vec::new()));
    for value in [1, 2, 3] {
        let stored = Rc::clone(&stored);
        let completions = Rc::clone(&completions);
        queue.submit(move |queue| {
            completions.borrow_mut().push(Box::new(move || {
                stored.set(value);
                queue.finished();
            }));
        });
    }
    assert_eq!(stored.get(), 0);
    while let Some(done) = completion_head(&completions) {
        done();
    }
    assert_eq!(stored.get(), 3);
}

#[test]
fn separate_queues_for_separate_targets_advance_independently() {
    let settings = SerialQueue::new();
    let google = SerialQueue::new();
    let log = Rc::new(RefCell::new(Vec::<String>::new()));
    let completions: Completions = Rc::new(RefCell::new(Vec::new()));
    for (queue, name) in [(&settings, "settings"), (&google, "google")] {
        let log = Rc::clone(&log);
        let completions = Rc::clone(&completions);
        queue.submit(move |queue| {
            log.borrow_mut().push(format!("start-{name}"));
            completions.borrow_mut().push(Box::new(move || {
                log.borrow_mut().push(format!("done-{name}"));
                queue.finished();
            }));
        });
    }
    assert_eq!(log.borrow().as_slice(), ["start-settings", "start-google"]);
    while let Some(done) = completion_head(&completions) {
        done();
    }
    assert_eq!(log.borrow().last().map(String::as_str), Some("done-google"));
}
