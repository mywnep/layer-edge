# layer-edge 开发说明

## 目标与范围

为 Linux Wayland 实现类似 [ShowyEdge](https://showyedge.pqrs.org/) 的输入法状态指示器。面向 niri 等支持 `zwlr_layer_shell_v1` 的合成器，让用户在全屏应用中也能看到每块屏幕的顶边色条。同类工具和差异见 [README](README.md#同类方案)。

当前版本只读取 Fcitx5 前端的启用状态，和不带参数的 `fcitx5-remote` 对齐。暂不识别 Rime 的 ASCII 模式等引擎内部切换。安装与可选的 niri 自启动示例见 README。

## Git 提交

提交标题采用 `类型: 简短说明`，使用小写前缀和英文冒号，冒号后留一个空格。实现调整用 `impl:`，新增功能用 `feat:`，文档更新用 `doc:`。

## 代码与约定

- 使用 Rust 2024。入口在 `src/main.rs`，命令行参数、颜色校验及预乘 Alpha 转换在 `src/config.rs`。
- `src/fcitx.rs` 通过会话 D-Bus 调用 `org.fcitx.Fcitx5` 服务的 `/controller` 对象上的 `org.fcitx.Fcitx.Controller1.State`。不主动拉起服务，不监听键盘，不修改输入法配置。
- 当前接口没有对应的状态变化信号。独立线程默认每 100 毫秒查询一次，仅在值变化时通知主循环。查询失败时清除旧状态并重试。
- `src/overlay.rs` 使用 Smithay Client Toolkit 和 calloop。每个输出单独创建 `Overlay` 层，锚定顶、左、右，独占区为 `-1`，输入区域为空，键盘交互为 `None`。首次 configure 后才提交缓冲区。输出热插拔、尺寸变化和隐藏后恢复都要能正常工作。
- 默认高度 3 个逻辑像素。`2` 为橙色，`1` 为蓝色，`0`、读取失败或颜色完全透明时移除图层。保留 `Cargo.lock`，忽略 `target/`。

## 构建与测试

集成测试需要 `dbus-daemon`，无需图形会话。

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release
```
