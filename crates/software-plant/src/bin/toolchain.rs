//! The toolchain simulator's executable: answers as the program its file is named after, as the
//! scenario that `SOFTWARE_PLANT_TOOLCHAIN` names scripts it.

use std::env;
use std::io;
use std::path::Path;
use std::process::ExitCode;

use software_plant::toolchain::{SCENARIO_ENV, ToolCall, run};

fn main() -> ExitCode {
    let mut words = env::args_os();
    let program = words
        .next()
        .as_deref()
        .and_then(|path| Path::new(path).file_name())
        .map(|name| name.to_string_lossy().trim_end_matches(".exe").to_owned())
        .unwrap_or_default();
    let call = ToolCall {
        program,
        args: words
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect(),
        dir: env::current_dir().unwrap_or_default(),
    };
    let Some(dir) = env::var_os(SCENARIO_ENV) else {
        eprintln!("toolchain simulator: `{SCENARIO_ENV}` names no scenario");
        return ExitCode::from(2);
    };
    match run(Path::new(&dir), &call, &mut io::stdout(), &mut io::stderr()) {
        Ok(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        Err(error) => {
            eprintln!("toolchain simulator: {error}");
            ExitCode::from(2)
        }
    }
}
