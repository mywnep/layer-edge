mod config;
mod input;
mod monitor;
mod overlay;

use anyhow::Result;
use clap::Parser;
use config::Options;

fn main() -> Result<()> {
    let options = Options::parse();
    if options.status {
        println!("{}", input::Reader::default().read(options.source)? as i32);
        return Ok(());
    }
    overlay::run(options)
}
