use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use opentranslate_core::QuickTranslateEvents;

use super::{attach_text_delivery, delivery_channel};

#[test]
fn the_event_sink_hands_the_text_to_the_delivery_receiver() {
    let (events, mut receiver) = delivery_channel();
    events.on_quick_translate_text("copied text".to_owned());
    let delivered = receiver.try_recv().unwrap_or_default();
    assert_eq!(delivered, "copied text");
}

#[test]
fn the_delivery_future_runs_the_handler_on_the_context_thread() {
    let (events, receiver) = delivery_channel();
    let (delivery_sender, delivery_receiver) = mpsc::channel::<(String, thread::ThreadId)>();
    let context = glib::MainContext::new();
    let (ready_sender, ready_receiver) = mpsc::channel::<thread::ThreadId>();
    let handler = thread::spawn(move || {
        let Ok(guard) = context.acquire() else {
            return;
        };
        let _ignored = ready_sender.send(thread::current().id());
        attach_text_delivery(&context, receiver, move |text| {
            let _ignored = delivery_sender.send((text, thread::current().id()));
        });
        drop(guard);
        for _ in 0..250 {
            if context.pending() {
                let _ignored = context.iteration(false);
            } else {
                thread::sleep(Duration::from_millis(20));
            }
        }
    });
    let context_thread = ready_receiver
        .recv_timeout(Duration::from_secs(2))
        .unwrap_or_else(|error| panic!("context thread: {error}"));
    thread::sleep(Duration::from_millis(50));
    events.on_quick_translate_text("from the core".to_owned());
    let (text, handler_thread) = delivery_receiver
        .recv_timeout(Duration::from_secs(5))
        .unwrap_or_else(|error| panic!("delivery: {error}"));
    assert_eq!(text, "from the core");
    assert_eq!(handler_thread, context_thread);
    let _ignored = handler.join();
}
