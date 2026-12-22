use std::process::ExitCode;

use ferruxe::app;
use ferruxe::cli::{self, Invocation};
use ferruxe::import;

fn main() -> ExitCode {
    let result = match cli::parse(std::env::args_os().skip(1)) {
        Ok(Invocation::Help) => {
            print!("{}", cli::HELP);
            return ExitCode::SUCCESS;
        }
        Ok(Invocation::Version) => {
            println!("ferruxe {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Ok(Invocation::Run(options)) => app::run(options),
        Ok(Invocation::Import(options)) => import::run(&options).map(|()| 0),
        Err(e) => Err(e),
    };
    match result {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("ferruxe: {e}");
            ExitCode::FAILURE
        }
    }
}
