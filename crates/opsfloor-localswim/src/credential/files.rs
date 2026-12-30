//! Reads localswim's two files on Windows: the receipt `service.json`, and `bot.json` in the folder that it names.
//!
//! `human.json` stands beside it and MUST NOT be read: OpsFloor is no human. What asks the system is handed in, so that the rest is
//! tested on every system.

use std::{
    io,
    path::Path,
    thread,
    time::{Duration, Instant},
};

use super::{Credential, NoCredential, format};

const RECEIPT: &str = "service.json";
const BOT: &str = "bot.json";

/// How long a file that somebody holds is waited for, for both files together.
const PATIENCE: Duration = Duration::from_secs(1);
const PAUSE: Duration = Duration::from_millis(20);

/// Reads both files. `read` gives all of a file and closes it. `unprotect` opens what Windows protected, or gives Windows' number.
pub(super) fn credential(
    receipt: &Path,
    mut read: impl FnMut(&Path) -> io::Result<Vec<u8>>,
    unprotect: impl FnOnce(&[u8]) -> Result<Vec<u8>, Option<i32>>,
) -> Result<Credential, NoCredential> {
    let until = Instant::now() + PATIENCE;
    let mut read = |path: &Path, file| {
        patiently(until, || read(path)).map_err(|why| NoCredential::Unreadable {
            file,
            code: why.raw_os_error(),
        })
    };

    let content = |file| move |wrong| NoCredential::Content { file, wrong };
    let receipt = format::receipt(&read(receipt, RECEIPT)?).map_err(content(RECEIPT))?;
    let bot = read(&receipt.folder.join(BOT), BOT)?;
    let protected = format::protected_token(&bot).map_err(content(BOT))?;
    let opened = unprotect(&protected).map_err(|code| NoCredential::Protected { code })?;
    let token = format::token(&opened).map_err(content(BOT))?;
    Credential::new(&receipt.base, &token)
}

/// Opens what Windows protected for this user.
#[cfg(windows)]
pub(super) fn unprotect(protected: &[u8]) -> Result<Vec<u8>, Option<i32>> {
    use windows_dpapi::{Scope, decrypt_data};

    // Of its error only Windows' number is taken.
    decrypt_data(protected, Scope::User, None).map_err(|why| {
        why.downcast_ref::<io::Error>()
            .and_then(io::Error::raw_os_error)
    })
}

/// Tries again while somebody else holds the file, as localswim does for a moment when it replaces its receipt.
fn patiently<T>(until: Instant, mut attempt: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    loop {
        match attempt() {
            Err(why) if is_held(&why) && Instant::now() < until => thread::sleep(PAUSE),
            result => return result,
        }
    }
}

fn is_held(why: &io::Error) -> bool {
    /// Windows' `ERROR_SHARING_VIOLATION` and `ERROR_LOCK_VIOLATION`.
    const HELD: [i32; 2] = [32, 33];
    why.raw_os_error().is_some_and(|code| HELD.contains(&code))
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::{
        super::{
            format::made_up::{FOLDER, blob, bot, hex, receipt, utf16},
            made_up::{BASE, TOKEN, all_text, shows},
        },
        *,
    };

    /// Stands in the blob, where Windows would have put what it protects.
    const IN_BLOB: &str = "Xk4vQ9-Zr8wJ2-Tn6yL5";

    /// Answers with these, one for each time that a file is read, and notes which one was asked for.
    struct Reads {
        answers: VecDeque<io::Result<Vec<u8>>>,
        asked: Vec<String>,
    }

    impl Reads {
        fn new(answers: impl IntoIterator<Item = io::Result<Vec<u8>>>) -> Self {
            Self {
                answers: answers.into_iter().collect(),
                asked: Vec::new(),
            }
        }

        fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
            self.asked.push(path.to_str().unwrap().to_owned());
            self.answers.pop_front().expect("One read too many")
        }
    }

    fn system<T>(code: i32) -> io::Result<T> {
        Err(io::Error::from_raw_os_error(code))
    }

    fn a_receipt() -> Vec<u8> {
        receipt(BASE, FOLDER).into_bytes()
    }

    fn a_bot() -> Vec<u8> {
        bot(&blob(IN_BLOB.as_bytes())).into_bytes()
    }

    #[test]
    fn both_files_give_the_credential() {
        let mut reads = Reads::new([Ok(a_receipt()), Ok(a_bot())]);
        let credential = credential(
            Path::new("a receipt"),
            |path| reads.read(path),
            |protected| {
                assert_eq!(protected, blob(IN_BLOB.as_bytes()));
                Ok(utf16(TOKEN))
            },
        )
        .unwrap();
        assert_eq!((credential.base(), credential.token()), (BASE, TOKEN));
        let bot = Path::new(FOLDER).join("bot.json");
        assert_eq!(reads.asked, ["a receipt", bot.to_str().unwrap()]);
    }

    #[test]
    fn a_file_that_is_held_is_read_again() {
        let mut reads = Reads::new([
            system(32),
            system(33),
            Ok(a_receipt()),
            system(32),
            system(32),
            Ok(a_bot()),
        ]);
        let credential = credential(
            Path::new("a receipt"),
            |path| reads.read(path),
            |_| Ok(utf16(TOKEN)),
        );
        assert_eq!(credential.unwrap().token(), TOKEN);
        assert_eq!(reads.asked.len(), 6);
    }

    #[test]
    fn a_file_that_stays_held_is_given_up() {
        let mut tries = 0;
        let result = patiently::<()>(Instant::now() + PAUSE * 3, || {
            tries += 1;
            system(32)
        });
        assert_eq!(result.unwrap_err().raw_os_error(), Some(32));
        assert!(tries > 1, "{tries}");
    }

    #[test]
    fn another_error_is_no_reason_to_wait() {
        for code in [2, 3, 5] {
            let mut reads = Reads::new([system(code)]);
            let refused = credential(
                Path::new("a receipt"),
                |path| reads.read(path),
                |_| Err(None),
            )
            .unwrap_err();
            let expected = NoCredential::Unreadable {
                file: RECEIPT,
                code: Some(code),
            };
            assert_eq!(refused, expected);
        }
    }

    /// Goes through every way in which this can fail, with a secret in every place that could have one.
    #[test]
    fn an_error_names_the_file_and_shows_nothing_of_it() {
        let in_blob = hex(IN_BLOB.as_bytes());
        let private = |text: &str| {
            shows(text, TOKEN)
                || shows(text, &in_blob)
                || shows(text, IN_BLOB)
                || shows(text, "private-folder")
        };
        // What it looks for would be found.
        for leak in [TOKEN, &in_blob, IN_BLOB, FOLDER] {
            assert!(private(&format!("Something with {leak} in it")));
        }

        let text = |text: String| Ok(text.into_bytes());
        let good_bot = bot(&blob(IN_BLOB.as_bytes()));
        let bad_receipts = [
            Err(io::Error::other(format!("{FOLDER}/{TOKEN}"))),
            text(format!("{{\"{TOKEN}")),
            text(format!("\"{TOKEN}\"")),
            text(format!("{{\"{TOKEN}\": 1}}")),
            text(receipt(TOKEN, FOLDER)),
            text(receipt(&format!("http://{TOKEN}@127.0.0.1:1"), FOLDER)),
            text(receipt(BASE, TOKEN)),
        ];
        let bad_bots = [
            Err(io::Error::other(format!("{FOLDER}/{TOKEN}"))),
            text(good_bot.replace('}', "")),
            text(good_bot.replace('{', &format!("{{\"{TOKEN}\": 1, "))),
            text(good_bot.replace("localswim-credential", TOKEN)),
            text(good_bot.replace(": 1", &format!(": \"{TOKEN}\""))),
            text(good_bot.replace("\"bot\"", &format!("\"{TOKEN}\""))),
            text(good_bot.replace(&in_blob, &in_blob.to_uppercase())),
            text(good_bot.replace(&in_blob, TOKEN)),
            text(bot(IN_BLOB.as_bytes())),
        ];
        let opened: [Result<Vec<u8>, _>; _] = [
            Err(None),
            Err(Some(13)),
            Ok(TOKEN.into()),
            Ok(utf16(&format!("{TOKEN}\n"))),
        ];

        let no_token = || Ok(utf16(TOKEN));
        let mut cases = Vec::new();
        cases.extend(bad_receipts.map(|bad| (RECEIPT, vec![bad], no_token())));
        cases.extend(bad_bots.map(|bad| (BOT, vec![Ok(a_receipt()), bad], no_token())));
        cases.extend(opened.map(|opened| (BOT, vec![Ok(a_receipt()), Ok(a_bot())], opened)));
        for (file, answers, opened) in cases {
            let mut reads = Reads::new(answers);
            let refused = credential(
                &Path::new(FOLDER).join(RECEIPT),
                |path| reads.read(path),
                |_| opened,
            )
            .unwrap_err();
            let text = all_text(&refused);
            assert!(!private(&text), "Something of {file} is shown");
            assert!(refused.to_string().contains(file), "Not {file}: {text}");
        }
    }
}

/// With real files, and with what Windows itself protects.
#[cfg(windows)]
#[cfg(test)]
mod windows_tests {
    use std::{
        fs::{self, OpenOptions},
        os::windows::fs::OpenOptionsExt as _,
        path::PathBuf,
        process::Command,
    };

    use tempfile::TempDir;
    use windows_dpapi::{Scope, encrypt_data};

    use super::{
        super::{
            format::made_up::{bot, receipt, utf16},
            made_up::{BASE, TOKEN, all_text, shows},
        },
        *,
    };

    /// A made-up localswim's files.
    struct Files {
        folder: TempDir,
        receipt: PathBuf,
    }

    impl Files {
        /// With this as `bot.json`.
        fn new(bot: &str) -> Self {
            let folder = TempDir::new().unwrap();
            let files = Self {
                receipt: folder.path().join(RECEIPT),
                folder,
            };
            fs::write(&files.receipt, files.start("first", BASE, bot)).unwrap();
            files
        }

        /// Makes the folder of one start, and gives the receipt for it.
        fn start(&self, name: &str, base: &str, bot: &str) -> String {
            let folder = self.folder.path().join(name);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(BOT), bot).unwrap();
            fs::write(folder.join("human.json"), "Not to be read").unwrap();
            receipt(base, folder.to_str().unwrap())
        }
    }

    fn protected(token: &str, scope: Scope, entropy: Option<&[u8]>) -> Vec<u8> {
        encrypt_data(&utf16(token), scope, entropy).unwrap()
    }

    fn for_this_user(token: &str) -> Vec<u8> {
        protected(token, Scope::User, None)
    }

    #[test]
    fn the_documented_files_give_the_credential() {
        let files = Files::new(&bot(&for_this_user(TOKEN)));
        let credential = Credential::from_receipt(&files.receipt).unwrap();
        assert_eq!((credential.base(), credential.token()), (BASE, TOKEN));
    }

    #[test]
    fn a_file_that_powershell_wrote_gives_the_credential() {
        const SCRIPT: &str = "
            $ErrorActionPreference = 'Stop'
            $secure = ConvertTo-SecureString $env:MADE_UP_TOKEN -AsPlainText -Force
            $credential = [ordered]@{
                format = 'localswim-credential'
                format_version = 1
                role = 'bot'
                token_dpapi_hex = ConvertFrom-SecureString $secure
            }
            [IO.File]::WriteAllText($env:MADE_UP_FILE, (ConvertTo-Json $credential))
        ";
        let files = Files::new("Not written yet");
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
            .env("MADE_UP_TOKEN", TOKEN)
            .env("MADE_UP_FILE", files.folder.path().join("first").join(BOT))
            // PowerShell 7 puts its own modules there, which Windows PowerShell cannot load.
            .env_remove("PSModulePath")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let credential = Credential::from_receipt(&files.receipt).unwrap();
        assert_eq!((credential.base(), credential.token()), (BASE, TOKEN));
    }

    #[test]
    fn what_windows_does_not_open_is_refused() {
        let mut changed = for_this_user(TOKEN);
        *changed.last_mut().unwrap() ^= 1;
        for blob in [protected(TOKEN, Scope::User, Some(b"Made up")), changed] {
            let files = Files::new(&bot(&blob));
            let refused = Credential::from_receipt(&files.receipt).unwrap_err();
            let NoCredential::Protected { code: Some(code) } = refused else {
                panic!("{refused}");
            };
            assert_ne!(code, 0);
            assert!(!shows(&all_text(&refused), TOKEN));
        }
    }

    #[test]
    fn what_is_protected_for_the_whole_computer_is_refused() {
        let files = Files::new(&bot(&protected(TOKEN, Scope::Machine, None)));
        let refused = Credential::from_receipt(&files.receipt).unwrap_err();
        assert!(
            matches!(refused, NoCredential::Content { file: BOT, .. }),
            "{refused}"
        );
    }

    #[test]
    fn a_receipt_that_is_held_for_a_moment_is_read_after_it() {
        let files = Files::new(&bot(&for_this_user(TOKEN)));
        let mut holder = Some(
            OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&files.receipt)
                .unwrap(),
        );
        // It is let go once Windows has refused the first try, however long that takes.
        let mut failures = Vec::new();
        let read = |path: &Path| {
            fs::read(path).inspect_err(|why| {
                failures.push(why.raw_os_error());
                drop(holder.take());
            })
        };
        let credential = credential(&files.receipt, read, unprotect).unwrap();
        assert_eq!(credential.token(), TOKEN);
        assert_eq!(failures, [Some(32)]);
    }

    #[test]
    fn a_receipt_that_stays_held_is_named_with_the_reason() {
        let files = Files::new(&bot(&for_this_user(TOKEN)));
        let _holder = OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&files.receipt)
            .unwrap();
        let refused = Credential::from_receipt(&files.receipt).unwrap_err();
        let expected = NoCredential::Unreadable {
            file: RECEIPT,
            code: Some(32),
        };
        assert_eq!(refused, expected);
    }

    #[test]
    fn a_replaced_receipt_gives_the_new_credential() {
        const NEW_BASE: &str = "http://127.0.0.1:18812";
        let new_token = TOKEN.replace("Made-up", "Renewed");
        let files = Files::new(&bot(&for_this_user(TOKEN)));
        let before = Credential::from_receipt(&files.receipt).unwrap();
        assert_eq!((before.base(), before.token()), (BASE, TOKEN));

        let new = files.start("second", NEW_BASE, &bot(&for_this_user(&new_token)));
        let beside = files.folder.path().join("service.json.new");
        fs::write(&beside, new).unwrap();
        fs::rename(&beside, &files.receipt).unwrap();
        fs::remove_dir_all(files.folder.path().join("first")).unwrap();

        let after = Credential::from_receipt(&files.receipt).unwrap();
        assert_eq!(
            (after.base(), after.token()),
            (NEW_BASE, new_token.as_str())
        );
    }

    #[test]
    fn a_receipt_that_is_not_there_is_said() {
        let files = Files::new("Not to be read");
        fs::remove_file(&files.receipt).unwrap();
        let refused = Credential::from_receipt(&files.receipt).unwrap_err();
        let expected = NoCredential::Unreadable {
            file: RECEIPT,
            code: Some(2),
        };
        assert_eq!(refused, expected);
    }
}
