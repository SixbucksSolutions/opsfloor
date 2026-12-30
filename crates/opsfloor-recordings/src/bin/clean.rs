//! Cleans raw recordings: `clean <windows|linux> <folder with the raw ones>`.

#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "A command talks to the one who runs it"
)]

use opsfloor_recordings::{clean, folder, schema};
use std::path::Path;
use std::{env, fs, process::ExitCode};

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [system, raw] = arguments.as_slice() else {
        eprintln!("Usage: clean <windows|linux> <folder with the raw recordings>");
        return ExitCode::FAILURE;
    };
    let mut result = ExitCode::SUCCESS;
    for name in schema::NAMES {
        let file = format!("{name}.jsonl");
        let target = folder().join(system);
        let done = fs::read_to_string(Path::new(raw).join(&file))
            .map_err(|why| why.to_string())
            .and_then(|text| clean::recording(system == "windows", name, &text))
            .and_then(|text| {
                fs::create_dir_all(&target)
                    .and_then(|()| fs::write(target.join(&file), text))
                    .map_err(|why| why.to_string())
            });
        match done {
            Ok(()) => println!("Cleaned {name}"),
            Err(why) => {
                eprintln!("Not cleaned: {name}. {why}");
                result = ExitCode::FAILURE;
            }
        }
    }
    result
}
