use std::process::ExitCode;

use clap::Parser as _;

fn main() -> ExitCode {
    torso_money_cli::run(torso_money_cli::Cli::parse())
}
