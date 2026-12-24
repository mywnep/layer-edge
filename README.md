# layer-edge

[简体中文](README.zh-CN.md)

layer-edge is a Wayland input method indicator written in Rust. A thin line at the top of each display changes color with your input method state. It stays visible over fullscreen windows, lets clicks through, and leaves keyboard focus and window layout alone.

| State | Default appearance |
| --- | --- |
| `2` Active | Orange `#FF6B35` |
| `1` Inactive | Blue `#3288FF` |
| `0` Closed | Hidden |
| Source unavailable | Hidden until the next successful query |

## Installation

You need a Wayland compositor that supports [wlr-layer-shell](https://wayland.app/protocols/wlr-layer-shell-unstable-v1), such as niri or Sway, plus D-Bus and either Fcitx5 or IBus. The settings window also uses the Wayland client library, libxkbcommon and Fontconfig. Its labels are in Chinese, so install a font with Chinese glyphs.

### Arch Linux

With `base-devel` installed, run these commands from the repository root as a regular user.

```sh
cd packaging/arch
makepkg -si
```

The [PKGBUILD](packaging/arch/PKGBUILD) builds the program from a pinned source archive and verifies the SHA-256 checksums of the archive and the desktop entry. The package installs `/usr/bin/layer-edge`, a settings launcher and an example at `/usr/share/doc/layer-edge/config.example.toml`.

### Cargo

Install a recent stable Rust toolchain, a C compiler, `pkg-config` and the D-Bus development files. From the repository root, run the following command.

```sh
cargo build --locked --release
```

Use `./target/release/layer-edge` in place of `layer-edge` below. To omit the settings window, add `--no-default-features` to the build command. Configuration files and live reload still work.

### Nix

With flakes enabled, `nix build` produces `result/bin/layer-edge`. You can also run `nix run .` for the indicator or `nix run . -- --settings` for the settings window. The flake defines packages for `x86_64-linux` and `aarch64-linux`.

## Usage

Run `layer-edge` in your Wayland session. Press `Ctrl+C` to stop it.

Open **Layer Edge Settings** from the application menu after installing the Arch or Nix package, or run `layer-edge --settings`. The [CPUI](https://github.com/DEEIX-AI/cpui) window edits the configuration file independently of the running indicator.

![Settings with separate previews for active and inactive colors, line height, input source and polling interval](docs/settings.png)

Click a color swatch to adjust color and opacity. To show the line only when the input method is active, select **隐藏** (Hide) under **停用时** (Inactive). The previews update immediately. Click **保存设置** (Save) to apply your changes, including any defaults restored with **恢复默认** (Reset).

## Configuration

The default file is `$XDG_CONFIG_HOME/layer-edge/config.toml`, falling back to `~/.config/layer-edge/config.toml`. To use another file, pass the same `--config FILE` to both commands.

You can start with the [full example](config.example.toml) or set just the keys you need. This configuration hides the line in Rime's ASCII mode and shows a four-pixel orange line in Chinese mode.

```toml
source = "fcitx5-rime"
height = 4
inactive = "#3288FF00"
```

| TOML key | Flag | Default | Values |
| --- | --- | --- | --- |
| `source` | `--source` | `fcitx5` | `fcitx5`, `fcitx5-rime`, `ibus` |
| `height` | `--height` | `3` | 1–64 logical pixels |
| `active` | `--active` | `#FF6B35` | `#RRGGBB` or `#RRGGBBAA` |
| `inactive` | `--inactive` | `#3288FF` | Same format. Alpha `00` hides the line. |
| `interval_ms` | `--interval-ms` | `100` | 16–60000 milliseconds |

Command-line flags take precedence over the file. Missing keys use their defaults. For example, `layer-edge --height 4 --inactive '#3288FF00'` fixes those two settings while the others follow the file.

The indicator checks the file every 500 ms. A missing file uses the defaults. Invalid settings stop startup. If a live edit is invalid, the indicator keeps the last working configuration until the file is fixed. If another program changed the file while the settings window was open, reload before saving.

## Input sources

- `fcitx5` follows the [Fcitx5 frontend state](https://github.com/fcitx/fcitx5/blob/master/src/tools/remote.cpp), just like `fcitx5-remote --check`. Switching modes inside an engine may leave this state unchanged.
- `fcitx5-rime` also queries [IsAsciiMode](https://github.com/fcitx/fcitx5-rime/blob/master/src/rimeservice.cpp) when Rime is active. ASCII mode counts as inactive. Other engines use the frontend state. This requires the fcitx5-rime D-Bus interface.
- `ibus` reads the [global engine](https://github.com/ibus/ibus/blob/main/src/ibusbus.c). An `xkb:` layout counts as inactive and any other nonempty engine as active. Internal engine modes are ignored. The connection uses `IBUS_ADDRESS` if set, otherwise `ibus address`.

Use `--status` to print one numeric state without connecting to Wayland. A failed query prints an error and exits with a nonzero status. layer-edge only reads state and never starts or switches your input method.

```sh
layer-edge --source fcitx5 --status
fcitx5-remote --check
layer-edge --source fcitx5-rime --status
layer-edge --source ibus --status
```

On niri, `niri msg layers` shows the visible line in the `layer-edge` namespace on the `Overlay` layer with keyboard interactivity set to `None`. Hiding the line removes its layer.

## Related projects

[ShowyEdge](https://showyedge.pqrs.org/) uses a persistent line to identify the current input source on macOS. Other approaches on Linux include the transient overlay in [wayland_fcitx5_indicator](https://github.com/K-REBO/wayland_fcitx5_indicator), the X11 popup in [fcitx5-floating-indicator](https://github.com/flyhigao/fcitx5-floating-indicator) and [Waybar custom modules](https://github.com/Alexays/Waybar/wiki/Module:-Custom).

See [AGENTS.md](AGENTS.md) for development and testing notes.

## License

[GNU General Public License version 3 only](LICENSE) (`GPL-3.0-only`).
