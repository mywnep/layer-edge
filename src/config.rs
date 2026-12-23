use std::{
    env, fmt, fs, io,
    path::{Path, PathBuf},
    str::FromStr,
};

use anyhow::{Context, Result, bail};
use clap::{Parser, ValueEnum};
use toml_edit::{DocumentMut, Item};

use crate::input::{Source, State};

#[derive(Parser, Debug)]
#[command(version, about = "在每块 Wayland 屏幕的顶边显示输入法状态")]
pub struct Options {
    /// 指定配置文件，默认使用 $XDG_CONFIG_HOME/layer-edge/config.toml
    #[arg(long, value_name = "FILE")]
    pub config: Option<PathBuf>,

    /// 打开设置窗口，编辑配置文件
    #[cfg(feature = "settings")]
    #[arg(long, conflicts_with_all = ["status", "height", "active", "inactive", "interval_ms", "source"])]
    pub settings: bool,

    /// 线条高度，单位为逻辑像素（默认 3）
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=64))]
    height: Option<u32>,

    /// 启用时的颜色（#RRGGBB 或 #RRGGBBAA）
    #[arg(long)]
    active: Option<Color>,

    /// 停用时的颜色（#RRGGBB 或 #RRGGBBAA）
    #[arg(long)]
    inactive: Option<Color>,

    /// 状态查询间隔，单位为毫秒（默认 100）
    #[arg(long, value_parser = clap::value_parser!(u32).range(16..=60_000))]
    interval_ms: Option<u32>,

    /// 输入法状态来源（默认 fcitx5）
    #[arg(long, value_enum)]
    source: Option<Source>,

    /// 只打印一次状态（0 关闭、1 停用、2 启用），无需 Wayland
    #[arg(long)]
    pub status: bool,
}

impl Options {
    pub fn path(&self) -> Result<PathBuf> {
        if let Some(path) = &self.config {
            return Ok(path.clone());
        }
        let base = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| env::home_dir().map(|home| home.join(".config")))
            .context("找不到配置目录，请使用 --config 指定路径")?;
        Ok(base.join("layer-edge/config.toml"))
    }

    pub fn apply(&self, file: Config) -> Config {
        Config {
            height: self.height.unwrap_or(file.height),
            active: self.active.unwrap_or(file.active),
            inactive: self.inactive.unwrap_or(file.inactive),
            interval_ms: self.interval_ms.unwrap_or(file.interval_ms),
            source: self.source.unwrap_or(file.source),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    pub height: u32,
    pub active: Color,
    pub inactive: Color,
    pub interval_ms: u32,
    pub source: Source,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            height: 3,
            active: Color([255, 107, 53, 255]),
            inactive: Color([50, 136, 255, 255]),
            interval_ms: 100,
            source: Source::Fcitx5,
        }
    }
}

impl Config {
    pub fn color(&self, state: State) -> Color {
        match state {
            State::Closed => Color::CLEAR,
            State::Inactive => self.inactive,
            State::Active => self.active,
        }
    }

    fn parse(text: &str) -> Result<Self> {
        let doc = text.parse::<DocumentMut>()?;
        let mut cfg = Config::default();
        for (key, item) in doc.iter() {
            let string = || item.as_str().with_context(|| format!("{key} 需要字符串"));
            match key {
                "height" => cfg.height = integer(key, item, 1, 64)?,
                "interval_ms" => cfg.interval_ms = integer(key, item, 16, 60_000)?,
                "active" => {
                    cfg.active = string()?
                        .parse()
                        .map_err(anyhow::Error::msg)
                        .context("active")?
                }
                "inactive" => {
                    cfg.inactive = string()?
                        .parse()
                        .map_err(anyhow::Error::msg)
                        .context("inactive")?
                }
                "source" => {
                    cfg.source = Source::from_str(string()?, false).map_err(anyhow::Error::msg)?
                }
                _ => bail!("未知配置项 {key}"),
            }
        }
        Ok(cfg)
    }
}

fn integer(key: &str, value: &Item, min: u32, max: u32) -> Result<u32> {
    value
        .as_integer()
        .and_then(|v| u32::try_from(v).ok())
        .filter(|v| (min..=max).contains(v))
        .with_context(|| format!("{key} 需要 {min} 至 {max} 之间的整数"))
}

/// Keep straight RGBA bytes so editing opacity never loses the original RGB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color(pub [u8; 4]);

impl Color {
    pub const CLEAR: Self = Self([0; 4]);

    pub fn pixel(self) -> [u8; 4] {
        let [r, g, b, a] = self.0;
        let premultiply = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
        u32::from_be_bytes([a, premultiply(r), premultiply(g), premultiply(b)]).to_ne_bytes()
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [r, g, b, a] = self.0;
        write!(f, "#{r:02X}{g:02X}{b:02X}")?;
        if a != 255 {
            write!(f, "{a:02X}")?;
        }
        Ok(())
    }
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
        Ok(Color(rgba.to_be_bytes()))
    }
}

pub fn read_text(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("无法读取 {}", path.display())),
    }
}

pub fn parse_file(path: &Path, text: &Option<String>) -> Result<Config> {
    Config::parse(text.as_deref().unwrap_or_default())
        .with_context(|| format!("无法解析 {}", path.display()))
}

#[cfg(feature = "settings")]
pub fn save(path: &Path, original: &Option<String>, config: Config) -> Result<String> {
    use std::io::Write;
    use toml_edit::Value;

    let mut doc = original
        .as_deref()
        .unwrap_or_default()
        .parse::<DocumentMut>()?;
    for (key, mut value) in [
        ("height", Value::from(i64::from(config.height))),
        ("active", Value::from(config.active.to_string())),
        ("inactive", Value::from(config.inactive.to_string())),
        ("interval_ms", Value::from(i64::from(config.interval_ms))),
        (
            "source",
            Value::from(config.source.to_possible_value().unwrap().get_name()),
        ),
    ] {
        if let Some(old) = doc.get(key).and_then(Item::as_value) {
            *value.decor_mut() = old.decor().clone();
        }
        doc[key] = Item::Value(value);
    }
    let text = doc.to_string();
    anyhow::ensure!(Config::parse(&text)? == config, "无法保存无效的设置");
    // Atomically replace the target, keeping a dotfiles symlink intact.
    let resolved;
    let path = if path.is_symlink() {
        resolved = fs::canonicalize(path)
            .with_context(|| format!("无法解析符号链接 {}", path.display()))?;
        &resolved
    } else {
        path
    };
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(text.as_bytes())?;
    tmp.as_file().sync_all()?;
    anyhow::ensure!(
        read_text(path)? == *original,
        "文件已被修改，请重新加载后再保存"
    );
    tmp.persist(path)?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_settings_use_original_defaults() {
        let cfg = Options::parse_from(["layer-edge"]).apply(Config::parse("").unwrap());
        assert_eq!(cfg.height, 3);
        assert_eq!(cfg.interval_ms, 100);
        assert_eq!(cfg.source, Source::Fcitx5);
        assert_eq!(cfg.color(State::Closed), Color::CLEAR);
        assert_eq!(
            cfg.color(State::Inactive).pixel(),
            0xff3288ff_u32.to_ne_bytes()
        );
        assert_eq!(
            cfg.color(State::Active).pixel(),
            0xffff6b35_u32.to_ne_bytes()
        );
    }

    #[test]
    fn cli_overrides_only_explicit_fields() {
        let config =
            Config::parse("height = 5\ninactive = '#1177fe00'\ninterval_ms = 800\nsource = 'ibus'")
                .unwrap();
        let cli = Options::parse_from(["layer-edge", "--height", "6", "--source", "fcitx5-rime"]);
        let effective = cli.apply(config);
        assert_eq!(effective.height, 6);
        assert_eq!(effective.interval_ms, 800);
        assert_eq!(effective.source, Source::Fcitx5Rime);
        assert_eq!(effective.inactive.to_string(), "#1177FE00");
        assert_eq!(effective.inactive.pixel(), [0; 4]);
        assert_eq!(config.height, 5);
    }

    #[test]
    fn color_keeps_unpremultiplied_rgba_until_render() {
        let color: Color = "#FF800080".parse().unwrap();
        assert_eq!(color.pixel(), 0x80804000_u32.to_ne_bytes());
        assert_eq!(color.to_string(), "#FF800080");
        for invalid in ["+12345", "#123", "#1234fffg", "赤赤", "#abcdefghi"] {
            assert!(invalid.parse::<Color>().is_err());
        }
    }

    #[test]
    fn invalid_values_are_rejected_in_toml_and_on_cli() {
        for bad in [
            "height=0",
            "height=65",
            "height=2.5",
            "interval_ms=15",
            "interval_ms=60001",
            "source='unknown'",
            "active=1",
            "inactive='red'",
            "typo=true",
            "[",
        ] {
            assert!(Config::parse(bad).is_err(), "{bad}");
        }
        for (key, value) in [
            ("--height", "0"),
            ("--height", "65"),
            ("--interval-ms", "15"),
            ("--source", "other"),
        ] {
            assert!(Options::try_parse_from(["layer-edge", key, value]).is_err());
        }
    }

    #[cfg(feature = "settings")]
    #[test]
    fn saving_through_a_symlink_updates_the_target() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("config.toml");
        let target = temp.path().join("dotfile");
        fs::write(&target, "height = 7\n").unwrap();
        std::os::unix::fs::symlink("dotfile", &file).unwrap();
        let saved = save(&file, &read_text(&file).unwrap(), Config::default()).unwrap();
        assert!(file.is_symlink());
        assert_eq!(fs::read_to_string(&target).unwrap(), saved);
    }

    #[cfg(feature = "settings")]
    #[test]
    fn settings_are_saved_without_clobbering_edits_or_comments() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("nested/config.toml");
        let original = read_text(&file).unwrap();
        assert_eq!(original, None);
        let mut config = Config::default();
        let saved = save(&file, &original, config).unwrap();
        assert_eq!(read_text(&file).unwrap(), Some(saved.clone()));
        let external = "# custom colors\nactive = '#ff840000' # hidden\n";
        fs::write(&file, external).unwrap();
        assert!(save(&file, &Some(saved), config).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), external);
        config.active = "#00BBCC00".parse().unwrap();
        config.source = Source::Fcitx5Rime;
        let saved = save(&file, &read_text(&file).unwrap(), config).unwrap();
        assert!(saved.contains("# custom colors"));
        assert!(saved.contains("# hidden"));
        assert_eq!(Config::parse(&saved).unwrap(), config);
        assert_eq!(
            parse_file(&file, &read_text(&file).unwrap()).unwrap(),
            config
        );
    }
}
