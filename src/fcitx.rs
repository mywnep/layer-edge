use std::{thread, time::Duration};

use anyhow::{Context, Result, bail};
use dbus::{
    Message,
    blocking::{BlockingSender, Connection},
};
use smithay_client_toolkit::reexports::calloop::channel;

/// The same three values printed by fcitx5-remote without arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum State {
    Closed = 0,
    Inactive = 1,
    Active = 2,
}

impl TryFrom<i32> for State {
    type Error = anyhow::Error;

    fn try_from(value: i32) -> Result<Self> {
        match value {
            0 => Ok(Self::Closed),
            1 => Ok(Self::Inactive),
            2 => Ok(Self::Active),
            other => bail!("未知的 Fcitx5 状态 {other}"),
        }
    }
}

#[derive(Default)]
pub struct Reader {
    bus: Option<Connection>,
}

impl Reader {
    pub fn read(&mut self) -> Result<State> {
        let bus = match &self.bus {
            Some(bus) if bus.channel().is_connected() => bus,
            _ => self
                .bus
                .insert(Connection::new_session().context("无法连接会话 D-Bus")?),
        };
        let mut request = Message::new_method_call(
            "org.fcitx.Fcitx5",
            "/controller",
            "org.fcitx.Fcitx.Controller1",
            "State",
        )
        .map_err(anyhow::Error::msg)?;
        // An indicator must not start an input method the user has stopped.
        request.set_auto_start(false);
        let reply = bus
            .send_with_reply_and_block(request, Duration::from_millis(500))
            .context("无法读取 Fcitx5 状态")?;
        State::try_from(reply.read1::<i32>()?)
    }
}

// Controller1 has no signal for State changes. Keep synchronous calls off the
// Wayland thread and wake it only when the displayed state might change.
pub fn watch(interval: Duration) -> channel::Channel<State> {
    let (tx, rx) = channel::channel();
    thread::spawn(move || {
        let mut reader = Reader::default();
        let mut previous = State::Closed;
        let mut failed = false;
        loop {
            let result = reader.read();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_accepts_controller_states() {
        for state in [State::Closed, State::Inactive, State::Active] {
            assert_eq!(State::try_from(state as i32).unwrap(), state);
        }
        for value in [-1, 3] {
            assert!(State::try_from(value).is_err());
        }
    }
}
