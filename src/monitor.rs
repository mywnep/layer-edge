use std::{thread, time::Duration};

use smithay_client_toolkit::reexports::calloop::channel;

use crate::input::{Reader, Source, State};

// Controller1 has no signal for State changes. Keep synchronous calls off the
// Wayland thread and wake it only when the displayed state might change.
pub fn watch(source: Source, interval: Duration) -> channel::Channel<State> {
    let (tx, rx) = channel::channel();
    thread::spawn(move || {
        let mut reader = Reader::default();
        let mut previous = State::Closed;
        let mut failed = false;
        loop {
            let result = reader.read(source);
            if !failed && let Err(error) = &result {
                eprintln!("layer-edge: {error:#}，将自动重试");
            }
            failed = result.is_err();
            let state = result.unwrap_or(State::Closed);
            if state != previous {
                if tx.send(state).is_err() {
                    break;
                }
                previous = state;
            }
            thread::sleep(if failed {
                interval.max(Duration::from_secs(1))
            } else {
                interval
            });
        }
    });
    rx
}
