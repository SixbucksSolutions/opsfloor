//! When a program began.

use jiff::Timestamp;

/// When the process with this number began. `None` when it is gone, and where the system does not say who holds a lock, as on Windows.
///
/// It is up to 0.03 seconds too early and never too late, so that no turn of the program itself seems older than it.
#[cfg(target_os = "linux")]
pub(crate) fn began(process: u32) -> Option<Timestamp> {
    use std::fs;

    use jiff::SignedDuration;

    let stat = fs::read_to_string(format!("/proc/{process}/stat")).ok()?;
    let now = Timestamp::now();
    let runs_for = fs::read_to_string("/proc/uptime").ok()?;
    // Linux gives programs 100 ticks for each second, whatever it counts itself.
    let began = SignedDuration::from_millis(start(&stat)?.checked_mul(10)?);
    let runs_for = runs_for.split(' ').next()?.parse().ok()?;
    let runs_for = SignedDuration::try_from_secs_f64(runs_for).ok()?;
    // How long the machine runs is cut to hundredths of a second.
    let ago = runs_for - began + SignedDuration::from_millis(10);
    now.checked_sub(ago).ok()
}

/// Field 22, in ticks since the machine began. The name of the program stands before it in brackets, and can hold anything.
#[cfg(target_os = "linux")]
fn start(stat: &str) -> Option<i64> {
    let (_, fields) = stat.rsplit_once(')')?;
    fields.split_ascii_whitespace().nth(19)?.parse().ok()
}

#[cfg(not(target_os = "linux"))]
pub(crate) const fn began(_process: u32) -> Option<Timestamp> {
    None
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::process::Command;

    use jiff::SignedDuration;

    use super::*;

    #[test]
    fn a_program_began_when_it_was_started() {
        let before = Timestamp::now();
        let mut child = Command::new("sleep").arg("60").spawn().unwrap();
        let after = Timestamp::now();
        let start = began(child.id());
        child.kill().unwrap();
        child.wait().unwrap();
        let start = start.unwrap();
        assert!(start <= after, "It is never too late");
        assert!(start >= before - SignedDuration::from_millis(40));
        assert_eq!(began(child.id()), None);
    }

    #[test]
    fn a_name_in_brackets_does_not_move_the_start() {
        let stat = "42 (a) (b)) S 1 42 42 0 -1 4194304 1 0 0 0 0 0 0 0 20 0 1 0 298443 1000 1";
        assert_eq!(start(stat), Some(298_443));
    }
}
