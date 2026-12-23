mod config;
mod fcitx;
mod overlay;

use anyhow::Result;
use clap::Parser;
use config::Options;

fn main() -> Result<()> {
    let options = Options::parse();
    if options.status {
        println!("{}", fcitx::Reader::default().read()? as i32);
        return Ok(());
    }
    overlay::run(options)
}
