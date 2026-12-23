# layer-edge

layer-edge 是用 Rust 编写的 Wayland 输入法指示器。它在每块屏幕的顶部画一条细线，用颜色提示当前输入法状态，全屏时也能看见。指示线不占用窗口布局空间，鼠标点击可以穿透，键盘焦点保持在原应用。

| 状态 | 默认显示 |
| --- | --- |
| `2` 启用 | 橙色 `#FF6B35` |
| `1` 停用 | 蓝色 `#3288FF` |
| `0` 关闭 | 隐藏 |
| 查询失败 | 隐藏并自动重试 |

## 构建和运行

运行需要支持 [wlr-layer-shell](https://wayland.app/protocols/wlr-layer-shell-unstable-v1) 的 Wayland 合成器（如 niri 或 Sway）、D-Bus、`libdbus-1` 和 Fcitx5 或 IBus。设置窗口还需要 Wayland 客户端库、libxkbcommon、Fontconfig 和中文字体。

### 使用 Cargo

安装近期稳定版 Rust、Cargo、C 编译器、`pkg-config` 和 D-Bus 开发库后，在仓库根目录执行以下命令。

```sh
cargo build --locked --release
```

如果只使用命令行和配置文件，可加 `--no-default-features` 跳过图形设置窗口。

### 使用 Nix

启用了 flakes 的 Nix 用户可以在仓库根目录使用 `nix build`，产物位于 `result/bin/layer-edge`。也可用 `nix run .` 启动指示器，或用 `nix run . -- --settings` 打开设置。flake 提供 `x86_64-linux` 和 `aarch64-linux` 两个目标。

## 启动与设置

在 Wayland 会话里运行指示器，按 `Ctrl+C` 退出。

```sh
./target/release/layer-edge
```

在另一个终端打开 [CPUI](https://github.com/DEEIX-AI/cpui) 设置窗口。它可以单独使用，关闭窗口不会影响已经运行的指示器。

```sh
./target/release/layer-edge --settings
```

![颜色设置，可预览输入法启用和停用时的颜色，调整线条高度、状态来源与查询间隔](docs/settings.png)

点击颜色块调整颜色和透明度。例如，在“停用时”下勾选“隐藏”，输入法停用时就不会显示指示线。预览会随操作更新，点击“保存设置”后，正在运行的指示器会自动应用修改。“恢复默认”也需要保存后才会生效。

### 配置文件

默认读取 `$XDG_CONFIG_HOME/layer-edge/config.toml`，未设置 `XDG_CONFIG_HOME` 时使用 `~/.config/layer-edge/config.toml`。文件可以只写需要修改的字段，也可以从[完整示例](config.example.toml)开始。下例在 Rime 的 ASCII 模式下隐藏指示线，在中文模式下显示一条 4 个逻辑像素高的橙色指示线。

```toml
source = "fcitx5-rime"
height = 4
inactive = "#3288FF00"
```

| 配置项 | 命令行 | 默认值 | 可选值 |
| --- | --- | --- | --- |
| `source` | `--source` | `fcitx5` | `fcitx5`、`fcitx5-rime`、`ibus` |
| `height` | `--height` | `3` | 1 至 64 个逻辑像素 |
| `active` | `--active` | `#FF6B35` | `#RRGGBB` 或 `#RRGGBBAA` |
| `inactive` | `--inactive` | `#3288FF` | 最后两位为透明度，`00` 隐藏 |
| `interval_ms` | `--interval-ms` | `100` | 16 至 60000 毫秒 |

**命令行参数优先于配置文件，未指定的字段使用默认值。** 例如 `./target/release/layer-edge --height 4 --inactive '#3288FF00'` 会固定高度和停用色，其他字段仍会跟随配置文件。使用自定义路径时，给指示器和设置窗口都传入 `--config /path/to/config.toml`。

指示器每 500 毫秒检查一次文件。文件不存在时使用默认值。启动时遇到无效配置会报错退出，运行中遇到无效修改会保留上次有效配置，修正文件后自动恢复读取。如果设置窗口提示文件已被其他程序修改，请先重新加载，再编辑和保存。

## 状态来源与排查

- `fcitx5` 默认只读 [Fcitx5 前端状态](https://github.com/fcitx/fcitx5/blob/master/src/tools/remote.cpp)，与 `fcitx5-remote --check` 对齐。Rime 内部切换 ASCII 时，前端可能仍保持启用。
- `fcitx5-rime` 在前端启用且当前引擎为 Rime 时，额外读取 [IsAsciiMode](https://github.com/fcitx/fcitx5-rime/blob/master/src/rimeservice.cpp)，将 ASCII 模式视为停用。其他引擎沿用前端状态。需要 fcitx5-rime 提供该 D-Bus 接口。
- `ibus` 根据 [IBus 全局引擎](https://github.com/ibus/ibus/blob/main/src/ibusbus.c)判断。`xkb:` 键盘布局视为停用，其他非空引擎视为启用，暂不区分引擎内部模式。连接时优先读取 `IBUS_ADDRESS`，否则调用 `ibus address`。

`--status` 打印一次状态值并退出，无需 Wayland。程序只查询状态，不主动启动或切换输入法。查询失败时，`--status` 会打印原因并以非零状态退出。

```sh
./target/release/layer-edge --source fcitx5 --status
fcitx5-remote --check
./target/release/layer-edge --source fcitx5-rime --status
./target/release/layer-edge --source ibus --status
```

在 niri 中可以用 `niri msg layers` 检查指示线的图层。命名空间为 `layer-edge`，图层为 `Overlay`，键盘交互为 `None`。隐藏时对应图层会被移除。

## 可选的 niri 自启动

先将可执行文件装到自己的目录。

```sh
install -Dm755 target/release/layer-edge "$HOME/.local/bin/layer-edge"
```

如果 niri 的 `PATH` 包含 `~/.local/bin`，可在 `~/.config/niri/config.kdl` 顶层加入以下[启动项](https://niri-wm.github.io/niri/Configuration:-Miscellaneous.html#spawn-at-startup)。也可以把程序名换成完整的绝对路径。

```kdl
spawn-at-startup "layer-edge"
```

## 同类方案

[ShowyEdge](https://showyedge.pqrs.org/) 在 macOS 的屏幕顶部用一条彩色细线提示当前输入源。调研到的 Linux 项目各有侧重。

- [wayland_fcitx5_indicator](https://github.com/K-REBO/wayland_fcitx5_indicator) 使用 Rust 和 layer shell，切换时在活动窗口中央短暂显示提示，随后淡出。
- [fcitx5-floating-indicator](https://github.com/flyhigao/fcitx5-floating-indicator) 在 X11 上显示跟随鼠标的中英文浮窗。
- [Waybar](https://github.com/Alexays/Waybar/wiki/Configuration) 支持覆盖图层和点击穿透，可以配合[自定义模块](https://github.com/Alexays/Waybar/wiki/Module:-Custom)及样式实现类似效果。

开发约定和测试命令见 [AGENTS.md](AGENTS.md)。
