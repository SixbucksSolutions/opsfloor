//! Cleans raw recordings: `clean <windows|linux|codex> <folder with the raw ones> [<chat> ...]`. Without a chat, it cleans all.

#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "A command talks to the one who runs it"
)]

use opsfloor_recordings::{clean, codex, folder, schema};
use std::path::Path;
use std::{env, fs, process::ExitCode};

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [system, raw, chats @ ..] = arguments.as_slice() else {
        eprintln!(
            "Usage: clean <windows|linux|codex> <folder with the raw recordings> [<chat> ...]"
        );
        return ExitCode::FAILURE;
    };
    let is_codex = system == "codex";
    let names: Vec<&str> = if is_codex {
        codex::NAMES.to_vec()
    } else {
        schema::all_names().collect()
    };
    if let Some(chat) = chats.iter().find(|chat| !names.contains(&chat.as_str())) {
        eprintln!("There is no chat {chat}");
        return ExitCode::FAILURE;
    }
    let mut result = ExitCode::SUCCESS;
    let wanted = |name: &&str| chats.is_empty() || chats.iter().any(|chat| chat == name);
    for name in names.into_iter().filter(wanted) {
        let file = format!("{name}.jsonl");
        let target = folder().join(if is_codex { codex::FOLDER } else { system });
        let done = fs::read_to_string(Path::new(raw).join(&file))
            .map_err(|why| why.to_string())
            .and_then(|text| {
                if is_codex {
                    codex::clean::recording(name, &text)
                } else {
                    clean::recording(system == "windows", name, &text)
                }
            })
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
