use std::str::FromStr;

use clap::Parser;

use crate::input::{Source, State};

#[derive(Parser, Debug)]
#[command(version, about = "在每块 Wayland 屏幕的顶边显示输入法状态")]
pub struct Options {
    /// 色条高度，单位为逻辑像素
    #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u32).range(1..=64))]
    pub height: u32,

    /// 启用时的颜色（#RRGGBB 或 #RRGGBBAA）
    #[arg(long, default_value = "#FF6B35")]
    active: Color,

    /// 停用时的颜色（#RRGGBB 或 #RRGGBBAA）
    #[arg(long, default_value = "#3288FF")]
    inactive: Color,

    /// 状态查询间隔，单位为毫秒
    #[arg(long, default_value_t = 100, value_parser = clap::value_parser!(u64).range(16..=60_000))]
    pub interval_ms: u64,

    /// 输入法状态来源
    #[arg(long, value_enum, default_value_t = Source::Fcitx5)]
    pub source: Source,

    /// 只打印一次状态（0 关闭、1 停用、2 启用），无需 Wayland
    #[arg(long)]
    pub status: bool,
}

impl Options {
    pub fn color(&self, state: State) -> Color {
        match state {
            State::Closed => Color::CLEAR,
            State::Inactive => self.inactive,
            State::Active => self.active,
        }
    }
}

/// A premultiplied ARGB8888 pixel in native byte order for wl_shm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color(pub [u8; 4]);

impl Color {
    pub const CLEAR: Self = Self([0; 4]);
}

impl FromStr for Color {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let hex = text.strip_prefix('#').unwrap_or(text);
        if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("颜色需要 6 或 8 位十六进制数字，例如 '#FF6B35' 或 '#3288FF80'");
        }
        let value = u32::from_str_radix(hex, 16).unwrap();
        let rgba = if hex.len() == 6 {
            (value << 8) | 0xff
        } else {
            value
        };
        let [r, g, b, a] = rgba.to_be_bytes();
        let premultiply = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
        let argb = u32::from_be_bytes([a, premultiply(r), premultiply(g), premultiply(b)]);
        Ok(Color(argb.to_ne_bytes()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_have_distinct_defaults_and_closed_is_clear() {
        let options = Options::parse_from(["layer-edge"]);
        assert_eq!(options.color(State::Closed), Color::CLEAR);
        assert_eq!(
            options.color(State::Inactive),
            Color(0xff3288ff_u32.to_ne_bytes())
        );
        assert_eq!(
            options.color(State::Active),
            Color(0xffff6b35_u32.to_ne_bytes())
        );
    }

    #[test]
    fn supports_transparent_and_premultiplied_colors() {
        let options = Options::parse_from([
            "layer-edge",
            "--active",
            "#FF800080",
            "--inactive",
            "abcdef00",
        ]);
        assert_eq!(options.color(State::Inactive), Color::CLEAR);
        assert_eq!(
            options.color(State::Active),
            Color(0x80804000_u32.to_ne_bytes())
        );
    }

    #[test]
    fn rejects_malformed_colors_and_invalid_bounds() {
        for color in ["#123", "++1234", "+12345", "12345g", "赤赤", "#123456789"] {
            assert!(color.parse::<Color>().is_err());
        }
        for (key, value) in [
            ("--height", "0"),
            ("--height", "65"),
            ("--interval-ms", "0"),
        ] {
            assert!(Options::try_parse_from(["layer-edge", key, value]).is_err());
        }
    }
}
