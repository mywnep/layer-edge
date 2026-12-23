mod config;
mod input;
mod monitor;
mod overlay;
#[cfg(feature = "settings")]
mod settings;

use anyhow::Result;
use clap::Parser;
use config::Options;

fn main() -> Result<()> {
    let options = Options::parse();
    let path = options.path()?;
    #[cfg(feature = "settings")]
    if options.settings {
        return settings::run(path);
    }
    let text = config::read_text(&path)?;
    let config = options.apply(config::parse_file(&path, &text)?);
    if options.status {
        println!("{}", input::Reader::default().read(config.source)? as i32);
        return Ok(());
    }
    overlay::run(monitor::watch(options, path, text, config))
}
