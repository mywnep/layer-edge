use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    time::Duration,
};

use dbus::{MessageType, blocking::Connection};

// Keep the mock name and all queries on a private bus, even on a real desktop.
struct PrivateBus(Child);

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn status_only_reads_controller_state_without_wayland() {
    let mut daemon = PrivateBus(
        Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("install dbus-daemon to run the integration test"),
    );
    let mut address = String::new();
    BufReader::new(daemon.0.stdout.take().unwrap())
        .read_line(&mut address)
        .unwrap();
    let address = address.trim();
    let bus = Connection::new_address(address).unwrap();
    bus.request_name("org.fcitx.Fcitx5", false, false, true)
        .unwrap();

    for value in [0_i32, 1, 2, 999] {
        let client = Command::new(env!("CARGO_BIN_EXE_layer-edge"))
            .env("DBUS_SESSION_BUS_ADDRESS", address)
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("WAYLAND_SOCKET")
            .env_remove("XDG_RUNTIME_DIR")
            .arg("--status")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let call = loop {
            let msg = bus
                .channel()
                .blocking_pop_message(Duration::from_secs(2))
                .unwrap()
                .expect("missing State call");
            if msg.msg_type() == MessageType::MethodCall {
                break msg;
            }
        };
        assert!(!call.get_auto_start());
        assert_eq!(call.path().as_deref(), Some("/controller"));
        assert_eq!(
            call.interface().as_deref(),
            Some("org.fcitx.Fcitx.Controller1")
        );
        assert_eq!(call.member().as_deref(), Some("State"));
        bus.channel()
            .send(call.method_return().append1(value))
            .unwrap();
        bus.channel().flush();

        let output = client.wait_with_output().unwrap();
        if value == 999 {
            assert!(!output.status.success());
            assert!(output.stdout.is_empty());
        } else {
            assert!(output.status.success(), "{output:?}");
            assert_eq!(output.stdout, format!("{value}\n").as_bytes());
        }
    }
}
