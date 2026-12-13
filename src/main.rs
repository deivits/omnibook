use std::process::ExitCode;

use omnibook::cli::{parse_args, run_cli, CliAction};
use omnibook::ui::launch_gui;

fn main() -> ExitCode {
    match parse_args(std::env::args()) {
        Ok(CliAction::LaunchGui(path)) => match launch_gui(path) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("Error al iniciar OmniBook: {err}");
                ExitCode::FAILURE
            }
        },
        Ok(action) => {
            if run_cli(action) == 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}
