# layer-edge 开发说明

## 目标与范围

为 Linux Wayland 实现类似 [ShowyEdge](https://showyedge.pqrs.org/) 的输入法状态指示器。面向 niri 等支持 `zwlr_layer_shell_v1` 的合成器，让每块屏幕顶部的指示线在全屏时也可见。修改使用说明时同步更新[英文 README](README.md) 和[中文 README](README.zh-CN.md)。

默认跟随 Fcitx5 前端，可选读取 Rime 的 ASCII 模式或 IBus 全局引擎。所有来源都只读，不监听键盘，不主动启动输入法服务，不修改输入法配置。

## Git 提交

提交标题采用 `类型: 简短说明`，使用小写前缀和英文冒号，冒号后留一个空格。实现调整用 `impl:`，新增功能用 `feat:`，文档更新用 `doc:`。

## 代码与约定

- 使用 Rust 2024。`src/main.rs` 处理指示器、`--status` 和 `--settings`。命令行参数优先于配置文件，缺失字段回退到默认值。保留 `Cargo.lock` 和 `flake.lock`，忽略 `target/` 和 Nix 构建链接。
- `src/config.rs` 负责 TOML、参数和颜色校验。默认路径为 `$XDG_CONFIG_HOME/layer-edge/config.toml` 或 `~/.config/layer-edge/config.toml`。颜色保留原始 RGBA，绘制时才预乘 Alpha。增减配置项时同步更新示例、设置窗口和 README。
- `src/settings.rs` 是由默认特性 `settings` 启用的 CPUI 窗口。它编辑独立草稿，保存时检查文件有无外部修改，保留批注并原子替换。禁用默认特性时仍需支持配置和热重载。
- `src/input.rs` 统一返回 `0` 关闭、`1` 停用、`2` 启用。默认查询 Fcitx5 `Controller1.State`。仅在选择 `fcitx5-rime` 且 Rime 已启用时查询 `IsAsciiMode`。IBus 使用独立总线读取 `GlobalEngine`，`xkb:` 布局算停用。
- `src/monitor.rs` 独立线程默认每 100 毫秒查状态，每 500 毫秒检查配置，仅在颜色或高度变化时通知主循环。输入法连接失败时清除旧状态并重试，运行中配置出错时保留上一次有效值。
- `src/overlay.rs` 使用 Smithay Client Toolkit 和 calloop。每个输出单独创建 `Overlay` 层，锚定顶、左、右，独占区为 `-1`，输入区域为空，键盘交互为 `None`。首次 configure 后才提交缓冲区。隐藏时移除图层，恢复后支持热插拔、缩放及调整高度。

## 构建与测试

`tests/frontend.rs` 使用 `dbus-daemon` 和 `tests/session.conf` 启动私有 D-Bus，验证 Fcitx5、Rime 和 IBus 的状态映射。无需图形会话。

```sh
cargo fmt --check
cargo test --locked
cargo test --locked --no-default-features
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --no-default-features --all-targets -- -D warnings
cargo build --locked --release
```

修改 flake 后，使用 `nix flake check --all-systems --no-build` 检查各架构定义，再使用 `nix build` 构建当前架构的包。

Arch Linux 的配方放在 `packaging/arch/`。更新源码版本时同步核对提交号、`pkgver` 和源码归档的 SHA-256。修改配方后，在该目录运行 `makepkg --printsrcinfo > .SRCINFO` 更新元数据，再用 `makepkg --cleanbuild --check` 验证。
