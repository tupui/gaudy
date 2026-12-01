//! What the schedule adds to `sync` (docs/bookkeeping.md): `--commit` keeps
//! the books in git, `--push` publishes them, and `--alert` says when they
//! are stale, or could not be committed or pushed.

use std::path::Path;
use std::process::Command;

use super::books::{OTHER, SALES, VOIDS};

/// Commits the ledger directory when it differs from `HEAD`. It commits the
/// directory's own files only, so the rest of the working tree stays as it
/// is, and only on `main`, so the books have one history.
pub fn commit(dir: &Path) -> Result<(), String> {
    if git(dir, &["status", "--porcelain", "--", "."])?.is_empty() {
        return Ok(());
    }
    let branch = git(dir, &["symbolic-ref", "--quiet", "--short", "HEAD"]).unwrap_or_default();
    if branch != "main" {
        return Err(format!(
            "{} changed, but the checkout is not on main: not committed",
            dir.display()
        ));
    }
    git(dir, &["add", "--all", "--", "."])?;
    let message = message(&git(dir, &["diff", "--cached", "--numstat", "--relative", "--", "."])?);
    git(dir, &["commit", "--quiet", "--message", &message, "--", "."])?;
    println!("committed: {message}");
    Ok(())
}

/// Pushes `main` to its upstream when every commit the upstream lacks
/// changes the ledger directory only. Other work waiting on `main` is never
/// published: the push then waits for the owner's own.
pub fn push(dir: &Path) -> Result<(), String> {
    let prefix = git(dir, &["rev-parse", "--show-prefix"])?;
    if prefix.is_empty() {
        return Err(format!(
            "{} is the repository's root, not a directory of the books: not pushed",
            dir.display()
        ));
    }
    let upstream = git(dir, &["rev-parse", "--abbrev-ref", "main@{upstream}"])?;
    // The commit that is checked is the one pushed, whatever lands on `main` meanwhile.
    let main = git(dir, &["rev-parse", "main"])?;
    let range = format!("{upstream}..{main}");
    let count: usize = git(dir, &["rev-list", "--count", &range])?
        .parse()
        .map_err(|e| format!("git rev-list: {e}"))?;
    if count == 0 {
        return Ok(());
    }
    // A rename names both its files, and a merge what it changed against each parent.
    let files = git(dir, &["log", "-m", "--no-renames", "--format=", "--name-only", &range])?;
    if let Some(other) = files.lines().find(|f| !f.is_empty() && !f.starts_with(&prefix)) {
        println!("not pushed: main also holds unpushed work, such as {other}");
        return Ok(());
    }
    let (remote, branch) = upstream
        .split_once('/')
        .ok_or_else(|| format!("main's upstream is {upstream}, not a remote branch"))?;
    git(
        dir,
        &["push", "--quiet", remote, &format!("{main}:refs/heads/{branch}")],
    )?;
    println!(
        "pushed {count} commit{} to {upstream}",
        if count == 1 { "" } else { "s" }
    );
    Ok(())
}

/// A notification on the Mac's screen. Failing to show one only prints: the
/// sync's own result goes on to the log either way.
pub fn alert(title: &str, why: &str) {
    let shown = run(Command::new("osascript").args([
        "-e",
        "on run argv",
        "-e",
        "display notification (item 2 of argv) with title (item 1 of argv)",
        "-e",
        "end run",
        title,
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

/// `git -C dir args`.
fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    run(Command::new("git").arg("-C").arg(dir).args(args))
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
