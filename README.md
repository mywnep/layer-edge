# layer-edge

layer-edge 是用 Rust 编写的 Wayland 输入法指示器。它在每块屏幕的顶边显示一条细色带，全屏时也能用余光确认 Fcitx5 的启用状态。色带不占用窗口布局空间，鼠标点击可以穿透，键盘焦点保持在原应用。

| Fcitx5 状态 | 默认显示 |
| --- | --- |
| `2` 启用 | 橙色 `#FF6B35` |
| `1` 停用 | 蓝色 `#3288FF` |
| `0` 关闭 | 隐藏 |
| 查询失败 | 隐藏并自动重试 |

**颜色只表示 Fcitx5 报告的状态。** 例如，Rime 内部从中文切换到 ASCII 时，如果 `fcitx5-remote` 仍然输出 `2`，色带就会保持橙色。本版只读状态，不切换输入法。

## 构建和运行

运行需要支持 [wlr-layer-shell](https://wayland.app/protocols/wlr-layer-shell-unstable-v1) 的 Wayland 合成器（如 niri 或 Sway）、会话 D-Bus、Fcitx5 和 `libdbus-1`。

### 使用 Distrobox 和 Podman

在仓库根目录执行以下命令。首次创建容器时会下载 Fedora Toolbox 镜像并安装编译依赖。宿主机无需安装 Rust。

```sh
export DBX_CONTAINER_MANAGER=podman
distrobox assemble create
distrobox enter --no-tty layer-edge-dev -- cargo build --locked --release
```

### 直接使用 Cargo

如果本机已安装近期稳定版 Rust、Cargo、C 编译器、`pkg-config` 和 D-Bus 开发库，可直接构建。

```sh
cargo build --locked --release
```

### 启动

构建完成后，在宿主机的 Wayland 会话中运行。按 `Ctrl+C` 退出。

```sh
./target/release/layer-edge
```

## 调整显示

默认高度为 3 个逻辑像素，每 100 毫秒通过同一条 D-Bus 连接查询一次状态。服务暂时不可用时，程序隐藏色带并自动重试。它不会主动启动 Fcitx5。

如果只想在启用时显示一条 4 个逻辑像素高的橙色带，可以这样启动。

```sh
./target/release/layer-edge --height 4 --active '#FF6B35' --inactive '#00000000'
```

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `--height` | `3` | 高度范围为 1 至 64 个逻辑像素 |
| `--active` | `#FF6B35` | 启用时的颜色 |
| `--inactive` | `#3288FF` | 停用时的颜色 |
| `--interval-ms` | `100` | 查询间隔范围为 16 至 60000 毫秒 |
| `--status` | 关闭 | 打印一次状态并退出，无需连接 Wayland |

颜色支持 `#RRGGBB` 和 `#RRGGBBAA`，最后两位为 Alpha 通道，`00` 表示完全透明。请用引号包住带 `#` 的颜色。

## 排查状态

```sh
./target/release/layer-edge --status
fcitx5-remote --check
```

这两条命令查询同一个[前端状态](https://github.com/fcitx/fcitx5/blob/master/src/tools/remote.cpp)。`--status` 无需连接 Wayland，查询失败会打印原因并以非零状态退出。如果状态值不变，检查快捷键切换的是 Fcitx5 的启用状态，还是输入法引擎内部模式。

在 niri 中可以用 `niri msg layers` 检查可见色带。命名空间为 `layer-edge`，图层为 `Overlay`，键盘交互为 `None`。隐藏时对应图层会被移除。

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

[ShowyEdge](https://showyedge.pqrs.org/) 在 macOS 上用常驻顶边色条提示当前输入源。调研到的 Linux 项目各有侧重。

- [wayland_fcitx5_indicator](https://github.com/K-REBO/wayland_fcitx5_indicator) 使用 Rust 和 layer shell，切换时在活动窗口中央短暂显示提示，随后淡出。
- [fcitx5-floating-indicator](https://github.com/flyhigao/fcitx5-floating-indicator) 在 X11 上显示跟随鼠标的中英文浮窗。
- [Waybar](https://github.com/Alexays/Waybar/wiki/Configuration) 支持覆盖图层和点击穿透，可以配合[自定义模块](https://github.com/Alexays/Waybar/wiki/Module:-Custom)及样式实现类似效果。

开发约定和测试命令见 [AGENTS.md](AGENTS.md)。
