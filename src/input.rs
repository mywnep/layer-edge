use std::{env, process::Command, time::Duration};

use anyhow::{Context, Result, bail, ensure};
use clap::ValueEnum;
use dbus::{
    Message,
    arg::{RefArg, Variant},
    blocking::{BlockingSender, Connection},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Source {
    Fcitx5,
    Fcitx5Rime,
    Ibus,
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
    connection: Option<(Source, Connection)>,
}

impl Reader {
    pub fn read(&mut self, source: Source) -> Result<State> {
        let bus = match &self.connection {
            Some((current, bus)) if *current == source && bus.channel().is_connected() => bus,
            _ => {
                let bus = match source {
                    Source::Fcitx5 | Source::Fcitx5Rime => {
                        Connection::new_session().context("无法连接会话 D-Bus")?
                    }
                    Source::Ibus => {
                        Connection::new_address(&ibus_address()?).context("无法连接 IBus 总线")?
                    }
                };
                &self.connection.insert((source, bus)).1
            }
        };
        match source {
            Source::Fcitx5 | Source::Fcitx5Rime => fcitx(bus, source == Source::Fcitx5Rime),
            Source::Ibus => ibus(bus),
        }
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

// IBus has its own bus. Discover its address only when opening a connection.
fn ibus_address() -> Result<String> {
    if let Ok(address) = env::var("IBUS_ADDRESS")
        && !address.is_empty()
    {
        return Ok(address);
    }
    let result = Command::new("ibus")
        .arg("address")
        .output()
        .context("找不到 ibus 命令，请安装 IBus 或设置 IBUS_ADDRESS")?;
    let address = String::from_utf8(result.stdout)?.trim().to_owned();
    ensure!(
        result.status.success() && !address.is_empty() && address != "(null)",
        "IBus 未运行"
    );
    Ok(address)
}

fn ibus(bus: &Connection) -> Result<State> {
    const IBUS: &str = "org.freedesktop.IBus";
    let request = Message::new_method_call(
        IBUS,
        "/org/freedesktop/IBus",
        "org.freedesktop.DBus.Properties",
        "Get",
    )
    .map_err(anyhow::Error::msg)?
    .append2(IBUS, "GlobalEngine");
    let reply = query(bus, request).context("无法读取 IBus 全局引擎")?;
    // Properties.Get wraps the variant containing the serialized IBusEngineDesc.
    let Variant(Variant(engine)) = reply.read1::<Variant<Variant<Box<dyn RefArg>>>>()?;
    let mut fields = engine.as_iter().context("无效的 IBus 引擎描述")?;
    ensure!(
        fields.next().and_then(RefArg::as_str) == Some("IBusEngineDesc"),
        "未知的 IBus 描述类型"
    );
    // The attachments dictionary precedes the engine name.
    let name = fields
        .nth(1)
        .and_then(RefArg::as_str)
        .context("缺少 IBus 引擎名")?;
    Ok(match name {
        "" => State::Closed,
        key if key.starts_with("xkb:") => State::Inactive,
        _ => State::Active,
    })
}
