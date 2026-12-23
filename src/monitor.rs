use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

use smithay_client_toolkit::reexports::calloop::channel;

use crate::{
    config::{self, Color, Config, Options},
    input::{Reader, State},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Display {
    pub color: Color,
    pub height: u32,
}

// Keep blocking D-Bus and filesystem calls off the Wayland loop. The two
// deadlines are independent so a long input polling interval never delays edits.
pub fn watch(
    options: Options,
    path: PathBuf,
    mut text: Option<String>,
    mut cfg: Config,
) -> channel::Channel<Display> {
    let (tx, rx) = channel::channel();
    thread::spawn(move || {
        let mut reader = Reader::default();
        let mut previous = None;
        let mut failed = false;
        let mut file_error = false;
        let mut next_query = Instant::now();
        let file_interval = Duration::from_millis(500);
        let mut next_file = next_query + file_interval;
        loop {
            let now = Instant::now();
            if now >= next_file {
                let reload = config::read_text(&path).and_then(|new_text| {
                    if new_text != text {
                        text = new_text;
                        let new_cfg = options.apply(config::parse_file(&path, &text)?);
                        if new_cfg != cfg {
                            cfg = new_cfg;
                            next_query = now;
                        }
                    }
                    Ok(())
                });
                if !file_error && let Err(error) = &reload {
                    eprintln!("layer-edge: {error:#}，继续使用上次有效配置");
                }
                file_error = reload.is_err();
                next_file = now + file_interval;
            }
            if now >= next_query {
                let result = reader.read(cfg.source);
                if !failed && let Err(error) = &result {
                    eprintln!("layer-edge: {error:#}，将自动重试");
                }
                failed = result.is_err();
                let display = Display {
                    height: cfg.height,
                    color: cfg.color(result.unwrap_or(State::Closed)),
                };
                if previous != Some(display) {
                    if tx.send(display).is_err() {
                        break;
                    }
                    previous = Some(display);
                }
                let interval = Duration::from_millis(cfg.interval_ms.into());
                next_query = Instant::now()
                    + if failed {
                        interval.max(Duration::from_secs(1))
                    } else {
                        interval
                    };
            }
            thread::sleep(
                next_query
                    .min(next_file)
                    .saturating_duration_since(Instant::now()),
            );
        }
    });
    rx
}
