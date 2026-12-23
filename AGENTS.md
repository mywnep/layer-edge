# layer-edge 开发说明

## 目标与范围

为 Linux Wayland 实现类似 [ShowyEdge](https://showyedge.pqrs.org/) 的输入法状态指示器。面向 niri 等支持 `zwlr_layer_shell_v1` 的合成器，让用户在全屏应用中也能看到每块屏幕的顶边色条。同类工具和差异见 [README](README.md#同类方案)。

当前版本只读取 Fcitx5 前端的启用状态，和不带参数的 `fcitx5-remote` 对齐。暂不识别 Rime 的 ASCII 模式等引擎内部切换。安装与可选的 niri 自启动示例见 README。

## Git 远端

主分支为 `main`。维护者工作区的 `origin` 指向北大 Git，`mirror` 指向 GitHub。普通 `git push` 推送到 `origin/main`。同步镜像时，先确认主仓库推送成功，再执行 `git push mirror main`。保留 `origin/main` 作为本地 `main` 的跟踪分支。

## 代码与约定

- 使用 Rust 2024。入口在 `src/main.rs`，命令行参数、颜色校验及预乘 Alpha 转换在 `src/config.rs`。
- `src/fcitx.rs` 通过会话 D-Bus 调用 `org.fcitx.Fcitx5` 服务的 `/controller` 对象上的 `org.fcitx.Fcitx.Controller1.State`。不主动拉起服务，不监听键盘，不修改输入法配置。
- 当前接口没有对应的状态变化信号。独立线程默认每 100 毫秒查询一次，仅在值变化时通知主循环。查询失败时清除旧状态并重试。
- `src/overlay.rs` 使用 Smithay Client Toolkit 和 calloop。每个输出单独创建 `Overlay` 层，锚定顶、左、右，独占区为 `-1`，输入区域为空，键盘交互为 `None`。首次 configure 后才提交缓冲区。输出热插拔、尺寸变化和隐藏后恢复都要能正常工作。
- 默认高度 3 个逻辑像素。`2` 为橙色，`1` 为蓝色，`0`、读取失败或颜色完全透明时移除图层。保留 `Cargo.lock`，忽略 `target/`。

## 开发环境与验证

从仓库根目录运行。使用 Distrobox 和 rootless Podman，容器定义见 `distrobox.ini`。首次执行 `distrobox assemble create`，已有 `layer-edge-dev` 时可跳过创建。默认使用上游源，拉取镜像或仓库遇到网络问题时可按需使用可信的 GH Proxy 加速。

```sh
export DBX_CONTAINER_MANAGER=podman
distrobox assemble create
distrobox enter --no-tty layer-edge-dev -- cargo fmt --check
distrobox enter --no-tty layer-edge-dev -- cargo test --locked
distrobox enter --no-tty layer-edge-dev -- cargo clippy --locked --all-targets -- -D warnings
distrobox enter --no-tty layer-edge-dev -- cargo build --locked --release
```

`tests/frontend.rs` 在私有 D-Bus 上模拟控制器，检查只读调用、合法状态和异常返回值。无需图形会话。

桌面验证时，在宿主机比较 `./target/release/layer-edge --status` 与 `fcitx5-remote --check`。运行 `./target/release/layer-edge`，核对全屏可见、点击穿透、焦点不变及多屏缩放。可在独立的无头 Sway 和私有 D-Bus 会话中模拟状态切换、服务重启和热插拔，避免打断正在使用的桌面。
