use std::path::PathBuf;

use anyhow::Result;
use cpui::{App, BaseColor, Color, IconName, Options, Rect, Sizing, Theme, Ui};

use crate::{
    config::{self, Config},
    input::Source,
};

const TITLE: &str = "颜色设置";
const HEIGHT_LABEL: &str = "线条高度";
const SOURCES: [(Source, &str); 3] = [
    (Source::Fcitx5, "Fcitx5"),
    (Source::Fcitx5Rime, "Fcitx5 + Rime"),
    (Source::Ibus, "IBus"),
];

pub fn run(path: PathBuf) -> Result<()> {
    let display_path = std::env::home_dir()
        .and_then(|home| path.strip_prefix(home).ok())
        .map(|relative| PathBuf::from("~").join(relative))
        .unwrap_or_else(|| path.clone());
    let mut app = Settings {
        path,
        display_path,
        original: None,
        saved: None,
        draft: Config::default(),
        previous_opacity: [255; 2],
        message: None,
    };
    app.reload();
    let themed = |t: Theme, accent| {
        t.with_base_color(BaseColor::Slate)
            .with_accent(Color::hex(accent))
            .with_radius(8.)
    };
    let options = Options::new(format!("Layer Edge · {TITLE}"))
        .app_id("layer-edge-settings")
        .size(560, 598)
        .min_size(400, 360)
        .themes(
            themed(Theme::light(), 0x2360cf),
            themed(Theme::dark(), 0x75aaff),
        );
    cpui::run(options, app).map_err(|err| anyhow::anyhow!("无法打开设置窗口，{err}"))
}

struct Settings {
    path: PathBuf,
    display_path: PathBuf,
    original: Option<String>,
    saved: Option<Config>,
    draft: Config,
    previous_opacity: [u8; 2],
    message: Option<Result<()>>,
}

impl Settings {
    fn reload(&mut self) {
        let result = config::read_text(&self.path).and_then(|text| {
            let config = config::parse_file(&self.path, &text)?;
            self.original = text;
            self.saved = Some(config);
            self.draft = config;
            self.previous_opacity = [255; 2];
            Ok(())
        });
        self.message = result.err().map(Err);
    }

    fn save(&mut self) {
        self.message = Some(
            config::save(&self.path, &self.original, self.draft).map(|text| {
                self.original = Some(text);
                self.saved = Some(self.draft);
            }),
        );
    }

    fn editor(&mut self, ui: &mut Ui<'_>) {
        let old = self.draft;
        let cfg = &mut self.draft;
        ui.row().w_fill().gap(16).children(|ui| {
            color_control(
                ui,
                "启用时",
                &mut cfg.active,
                cfg.height,
                &mut self.previous_opacity[0],
            );
            color_control(
                ui,
                "停用时",
                &mut cfg.inactive,
                cfg.height,
                &mut self.previous_opacity[1],
            );
        });
        ui.card().p(16).gap(14).children(|ui| {
            ui.row().w_fill().gap(12).items_center().children(|ui| {
                ui.text(HEIGHT_LABEL).font_medium();
                ui.slider(&mut cfg.height, 1..=64).aria_label(HEIGHT_LABEL);
                ui.number_input(&mut cfg.height, 1..=64)
                    .w(84)
                    .aria_label(HEIGHT_LABEL);
                ui.text("px").muted().w(22);
            });
            ui.separator();
            ui.row().w_fill().gap(12).items_center().children(|ui| {
                ui.text("状态来源").font_medium();
                ui.spacer();
                ui.select(&mut cfg.source, &SOURCES)
                    .w(166)
                    .aria_label("状态来源");
            });
            ui.text(match cfg.source {
                Source::Fcitx5 => "跟随 Fcitx5 的启用状态，忽略输入引擎内部切换。",
                Source::Fcitx5Rime => "使用 Rime 时，ASCII 模式显示为停用。",
                Source::Ibus => "IBus 键盘布局显示为停用，其他全局引擎显示为启用。",
            })
            .muted()
            .text_sm();
            ui.separator();
            ui.row().w_fill().gap(12).items_center().children(|ui| {
                ui.text("查询间隔").font_medium();
                ui.spacer();
                ui.number_input(&mut cfg.interval_ms, 16..=60_000)
                    .w(132)
                    .aria_label("查询间隔");
                ui.text("ms").muted().w(22);
            });
        });
        if self.draft != old {
            self.message = None;
        }
    }
}

impl App for Settings {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let theme = ui.theme();
        ui.column().fill().items_center().children(|ui| {
            ui.scroll().fill().max_w(640).p(24).gap(18).children(|ui| {
                ui.row().w_fill().items_center().gap(10).children(|ui| {
                    ui.title(TITLE).font_normal();
                    ui.spacer();
                    if ui
                        .button("重新加载")
                        .ghost()
                        .icon(IconName::RotateCcw)
                        .tooltip("从文件重新读取设置，丢弃未保存的修改")
                        .clicked()
                    {
                        self.reload();
                    }
                });
                if self.saved.is_some() {
                    self.editor(ui);
                }
                ui.text(self.display_path.display())
                    .muted()
                    .text_sm()
                    .truncate()
                    .w_fill()
                    .tooltip(self.path.display());
                if let Some(Err(error)) = &self.message {
                    ui.text(format!("{error:#}"))
                        .text_color(theme.danger)
                        .text_sm();
                }
                if let Some(saved) = self.saved {
                    ui.row().w_fill().gap(12).items_center().children(|ui| {
                        if ui.button("恢复默认").outline().clicked() {
                            self.draft = Config::default();
                            self.previous_opacity = [255; 2];
                            self.message = None;
                        }
                        ui.spacer();
                        if self.draft != saved {
                            ui.text("未保存").text_sm().muted();
                        } else if matches!(self.message, Some(Ok(()))) {
                            ui.text("已保存").text_sm().text_color(theme.success);
                        }
                        if ui
                            .button("保存设置")
                            .primary()
                            .icon(IconName::Save)
                            .disabled(self.original.is_some() && self.draft == saved)
                            .clicked()
                        {
                            self.save();
                        }
                    });
                }
            });
        });
    }
}

fn color_control(
    ui: &mut Ui<'_>,
    label: &str,
    color: &mut config::Color,
    height: u32,
    previous_opacity: &mut u8,
) {
    let [r, g, b, a] = color.0.map(|byte| f32::from(byte) / 255.);
    let mut swatch = Color { r, g, b, a };
    let presets = [0xff6b35, 0x3288ff, 0x0bb58b, 0xef476f, 0x9460ee, 0xffc53e].map(Color::hex);
    ui.column().w_fill().gap(9).children(|ui| {
        ui.text(label).font_medium();
        // Both previews show the same desktop at the chosen logical thickness.
        ui.canvas(Sizing::FILL, 100)
            .rounded(8)
            .pointer_events_none()
            .paint(|p| {
                let (w, h) = p.size();
                let bg = Color::hex(0x19243a);
                let panel = Color::hex(0x283750);
                let line = Color::hex(0x475f80);
                p.rect(Rect::new(0., 0., w, h), bg);
                p.rounded(Rect::new(12., 17., w - 24., h - 5.), 6., panel);
                for x in [22., 30., 38.] {
                    p.rounded(Rect::new(x, 25., 4., 4.), 2., Color::hex(0x8496af));
                }
                p.rect(Rect::new(12., 36., w - 24., 1.), line);
                for (i, length) in [0.50, 0.77, 0.63, 0.36].iter().enumerate() {
                    let indent = if i == 1 || i == 2 { 12. } else { 0. };
                    p.rounded(
                        Rect::new(24. + indent, 48. + 12. * i as f32, (w - 54.) * length, 4.),
                        2.,
                        line,
                    );
                }
                p.rect(Rect::new(0., 0., w, height as f32), swatch);
            });
        ui.row().w_fill().items_center().children(|ui| {
            if ui
                .color_picker(&mut swatch)
                .alpha()
                .presets(&presets)
                .aria_label(format!("{label}的线条颜色"))
                .changed()
            {
                *color = config::Color(
                    [swatch.r, swatch.g, swatch.b, swatch.a].map(|c| (255. * c).round() as u8),
                );
            }
            ui.spacer();
            let mut hidden = color.0[3] == 0;
            if ui
                .checkbox(&mut hidden, "隐藏")
                .aria_label(format!("隐藏{label}的线条"))
                .changed()
            {
                if hidden {
                    *previous_opacity = color.0[3];
                    color.0[3] = 0;
                } else {
                    color.0[3] = *previous_opacity;
                }
            }
        });
    });
}
