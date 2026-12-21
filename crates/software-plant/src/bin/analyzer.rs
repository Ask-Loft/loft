//! The rust-analyzer simulator's executable: answers `rust-analyzer` as the scenario that
//! `SOFTWARE_PLANT_RUST_ANALYZER` names scripts it.

use std::env;
use std::io;
use std::path::Path;
use std::process::ExitCode;

use software_plant::analyzer::{SCENARIO_ENV, run};

fn main() -> ExitCode {
    let args: Vec<String> = env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let Some(dir) = env::var_os(SCENARIO_ENV) else {
        eprintln!("rust-analyzer simulator: `{SCENARIO_ENV}` names no scenario");
        return ExitCode::from(2);
    };
    match run(Path::new(&dir), &args, &mut io::stderr()) {
        Ok(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        Err(error) => {
            eprintln!("rust-analyzer simulator: {error}");
            ExitCode::from(2)
        }
    }
}
