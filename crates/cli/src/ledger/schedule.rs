//! What the schedule adds to `sync` (docs/bookkeeping.md): `--commit` keeps
//! the books in git, and `--alert` says when they are stale.

use std::path::Path;
use std::process::Command;

use super::books::{OTHER, SALES, VOIDS};

/// Commits the ledger directory when it differs from `HEAD`. It commits the
/// directory's own files only, so the rest of the working tree stays as it
/// is, and only on `main`, so the books have one history. It never pushes.
pub fn commit(dir: &Path) -> Result<(), String> {
    let git = |args: &[&str]| run(Command::new("git").arg("-C").arg(dir).args(args));
    if git(&["status", "--porcelain", "--", "."])?.is_empty() {
        return Ok(());
    }
    let branch = git(&["symbolic-ref", "--quiet", "--short", "HEAD"]).unwrap_or_default();
    if branch != "main" {
        return Err(format!(
            "{} changed, but the checkout is not on main: not committed",
            dir.display()
        ));
    }
    git(&["add", "--all", "--", "."])?;
    let message = message(&git(&["diff", "--cached", "--numstat", "--relative", "--", "."])?);
    git(&["commit", "--quiet", "--message", &message, "--", "."])?;
    println!("committed: {message}");
    Ok(())
}

/// A notification on the Mac's screen. Failing to show one only prints: the
/// sync's own result goes on to the log either way.
pub fn alert(why: &str) {
    let shown = run(Command::new("osascript").args([
        "-e",
        "on run argv",
        "-e",
        "display notification (item 2 of argv) with title (item 1 of argv)",
        "-e",
        "end run",
        "GAUDY books are stale",
        why,
    ]));
    if let Err(e) = shown {
        eprintln!("gaudy: no alert: {e}");
    }
}

/// `Book 2 sales, 1 other payment and 1 void`: the rows added, from
/// `git diff --numstat`.
fn message(numstat: &str) -> String {
    let added = |file: &str| -> usize {
        numstat
            .lines()
            .filter_map(|line| {
                let mut fields = line.split('\t');
                let added = fields.next()?.parse::<usize>().ok()?;
                fields.next()?;
                (fields.next()? == file).then_some(added)
            })
            .sum()
    };
    let parts: Vec<String> = [
        (SALES, "sale", "sales"),
        (OTHER, "other payment", "other payments"),
        (VOIDS, "void", "voids"),
    ]
    .into_iter()
    .map(|(file, one, many)| (added(file), one, many))
    .filter(|(n, ..)| *n > 0)
    .map(|(n, one, many)| format!("{n} {}", if n == 1 { one } else { many }))
    .collect();
    match parts.as_slice() {
        [] => "Update the books".into(),
        [one] => format!("Book {one}"),
        [rest @ .., last] => format!("Book {} and {last}", rest.join(", ")),
    }
}

/// Runs `command` and returns its output, or its error output as the error.
fn run(command: &mut Command) -> Result<String, String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let out = command.output().map_err(|e| format!("{name}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
    } else {
        Err(format!("{name}: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}
