use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    time::Duration,
};

use dbus::{
    Message, MessageType,
    arg::{PropMap, Variant},
    blocking::Connection,
};

// Never register a mock service on the user's bus, even when testing on a desktop.
struct PrivateBus {
    daemon: Child,
    address: String,
    connection: Connection,
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

impl PrivateBus {
    fn new(name: &str) -> Self {
        let mut daemon = Command::new("dbus-daemon")
            .args([
                "--config-file=tests/session.conf",
                "--nofork",
                "--print-address=1",
            ])
            .stdout(Stdio::piped())
            .spawn()
            .expect("install dbus-daemon to run the integration test");
        let mut address = String::new();
        BufReader::new(daemon.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        let address = address.trim().to_owned();
        assert!(
            !address.is_empty(),
            "private dbus-daemon did not return an address"
        );
        let connection = Connection::new_address(&address).unwrap();
        connection.request_name(name, false, false, true).unwrap();
        Self {
            daemon,
            address,
            connection,
        }
    }

    fn client(&self, source: &str) -> Child {
        Command::new(env!("CARGO_BIN_EXE_layer-edge"))
            .env("DBUS_SESSION_BUS_ADDRESS", &self.address)
            .env("IBUS_ADDRESS", &self.address)
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("WAYLAND_SOCKET")
            .env_remove("XDG_RUNTIME_DIR")
            .args(["--status", "--config", "/dev/null", "--source", source])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    }

    fn call(&self, path: &str, interface: &str, method: &str) -> Message {
        let call = loop {
            let msg = self
                .connection
                .channel()
                .blocking_pop_message(Duration::from_secs(2))
                .unwrap()
                .expect("missing state query");
            if msg.msg_type() == MessageType::MethodCall {
                break msg;
            }
        };
        assert!(!call.get_auto_start());
        assert_eq!(call.path().as_deref(), Some(path));
        assert_eq!(call.interface().as_deref(), Some(interface));
        assert_eq!(call.member().as_deref(), Some(method));
        call
    }

    fn reply(&self, reply: Message) {
        self.connection.channel().send(reply).unwrap();
        self.connection.channel().flush();
    }

    fn controller(&self, method: &str) -> Message {
        self.call("/controller", "org.fcitx.Fcitx.Controller1", method)
            .method_return()
    }
}

fn expect_status(client: Child, expected: i32) {
    let output = client.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, format!("{expected}\n").as_bytes());
}

#[test]
fn status_only_reads_controller_state_without_wayland() {
    let bus = PrivateBus::new("org.fcitx.Fcitx5");
    for value in [0_i32, 1, 2, 999] {
        let client = bus.client("fcitx5");
        bus.reply(bus.controller("State").append1(value));
        if value == 999 {
            let output = client.wait_with_output().unwrap();
            assert!(!output.status.success());
            assert!(output.stdout.is_empty());
        } else {
            expect_status(client, value);
        }
    }
}

#[test]
fn rime_is_queried_only_when_selected_and_active() {
    let bus = PrivateBus::new("org.fcitx.Fcitx5");
    for (state, engine, ascii, expected) in [
        (1, "rime", false, 1),
        (2, "pinyin", true, 2),
        (2, "rime", true, 1),
        (2, "rime", false, 2),
    ] {
        let cli = bus.client("fcitx5-rime");
        bus.reply(bus.controller("State").append1(state));
        if state == 2 {
            bus.reply(bus.controller("CurrentInputMethod").append1(engine));
            if engine == "rime" {
                bus.reply(
                    bus.call("/rime", "org.fcitx.Fcitx.Rime1", "IsAsciiMode")
                        .method_return()
                        .append1(ascii),
                );
            }
        }
        expect_status(cli, expected);
    }
}

#[test]
fn ibus_distinguishes_layouts_from_input_engines() {
    let bus = PrivateBus::new("org.freedesktop.IBus");
    for (name, expected) in [("xkb:us::eng", 1), ("libpinyin", 2), ("", 0)] {
        let cli = bus.client("ibus");
        let call = bus.call(
            "/org/freedesktop/IBus",
            "org.freedesktop.DBus.Properties",
            "Get",
        );
        assert_eq!(
            call.read2::<&str, &str>().unwrap(),
            ("org.freedesktop.IBus", "GlobalEngine")
        );
        let desc = ("IBusEngineDesc", PropMap::new(), name, "long name");
        bus.reply(call.method_return().append1(Variant(Variant(desc))));
        expect_status(cli, expected);
    }
}
