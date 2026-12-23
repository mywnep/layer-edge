use std::time::Duration;

use anyhow::{Context, Result, bail};
use clap::ValueEnum;
use dbus::{
    Message,
    blocking::{BlockingSender, Connection},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Source {
    Fcitx5,
    Fcitx5Rime,
}

/// Keep the numeric contract of fcitx5-remote for every source.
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
    pub fn read(&mut self, source: Source) -> Result<State> {
        let bus = match &self.bus {
            Some(bus) if bus.channel().is_connected() => bus,
            _ => self
                .bus
                .insert(Connection::new_session().context("无法连接会话 D-Bus")?),
        };
        fcitx(bus, source == Source::Fcitx5Rime)
    }
}

fn query(bus: &Connection, mut request: Message) -> Result<Message> {
    // The indicator must never activate a service the user has stopped.
    request.set_auto_start(false);
    Ok(bus.send_with_reply_and_block(request, Duration::from_millis(500))?)
}

fn fcitx(bus: &Connection, check_rime: bool) -> Result<State> {
    let call = |path: &str, interface: &str, method: &str| {
        let request = Message::new_method_call("org.fcitx.Fcitx5", path, interface, method)
            .map_err(anyhow::Error::msg)?;
        query(bus, request).with_context(|| format!("无法读取 Fcitx5 {method}"))
    };
    let controller = |method| call("/controller", "org.fcitx.Fcitx.Controller1", method);
    let state = State::try_from(controller("State")?.read1::<i32>()?)?;
    if check_rime
        && state == State::Active
        && controller("CurrentInputMethod")?.read1::<String>()? == "rime"
        && call("/rime", "org.fcitx.Fcitx.Rime1", "IsAsciiMode")?.read1::<bool>()?
    {
        return Ok(State::Inactive);
    }
    Ok(state)
}
