use std::path::PathBuf;
use std::process::ExitCode;

use ferruxe::app;
use ferruxe::cli::{self, Invocation};
use ferruxe::config::{self, Paths};
use ferruxe::i18n::Catalog;
use ferruxe::import;

/// The language of the configuration, or else that of the environment.
fn catalog(config: Option<PathBuf>) -> &'static Catalog {
    config::load(&Paths::from_env(config)).lang.catalog()
}

fn main() -> ExitCode {
    let mut config = None;
    let result = match cli::parse(std::env::args_os().skip(1)) {
        Ok(Invocation::Help) => {
            println!("{}", catalog(None).get("usage"));
            return ExitCode::SUCCESS;
        }
        Ok(Invocation::Version) => {
            println!("ferruxe {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Ok(Invocation::Run(options)) => {
            config.clone_from(&options.config);
            app::run(options)
        }
        Ok(Invocation::Import(options)) => {
            config.clone_from(&options.config);
            import::run(&options, catalog(options.config.clone())).map(|()| 0)
        }
        Err(e) => Err(e),
    };
    match result {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("ferruxe: {}", catalog(config).text(&e));
            ExitCode::FAILURE
        }
    }
}
