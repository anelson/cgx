use std::{env, path::Path, process::Command};

use jiff::{Timestamp, tz::Offset};

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8(output.stdout).ok()?.trim_end().to_owned())
}

fn watch_git_head() {
    let Some(head) = git(&["rev-parse", "--git-path", "HEAD"]) else {
        return;
    };
    println!("cargo:rerun-if-changed={head}");
    if let Some(branch) = git(&["symbolic-ref", "--quiet", "HEAD"]) {
        if let Some(path) = git(&["rev-parse", "--git-path", &branch]) {
            // A commit on a packed branch creates a loose ref in this directory.
            if let Some(path) = Path::new(&path).ancestors().find(|path| path.exists()) {
                println!("cargo:rerun-if-changed={}", path.display());
            }
        }
        if let Some(path) = git(&["rev-parse", "--git-path", "packed-refs"]) {
            if Path::new(&path).is_file() {
                println!("cargo:rerun-if-changed={path}");
            }
        }
    }
}

fn commit_date(seconds: &str) -> Option<String> {
    let timestamp = Timestamp::from_second(seconds.parse().ok()?).ok()?;
    Some(Offset::UTC.to_datetime(timestamp).date().to_string())
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    for name in [
        "VERGEN_GIT_SHA",
        "VERGEN_GIT_COMMIT_DATE",
        "VERGEN_IDEMPOTENT",
        "SOURCE_DATE_EPOCH",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    watch_git_head();

    // Generate the git version information which will be available at compile time in env vars
    // that are used to construct the `--version` output of the binary.
    let log = git(&["log", "-1", "--no-show-signature", "--format=%h %ct", "HEAD"]);
    let commit = log.as_deref().and_then(|line| line.split_once(' '));
    let sha_override = env::var("VERGEN_GIT_SHA").ok();
    let sha = sha_override.as_deref().or_else(|| commit.map(|(sha, _)| sha));
    let date = env::var("VERGEN_GIT_COMMIT_DATE").ok().or_else(|| {
        if let Ok(epoch) = env::var("SOURCE_DATE_EPOCH") {
            commit_date(&epoch)
        } else if env::var_os("VERGEN_IDEMPOTENT").is_some() {
            None
        } else {
            commit.and_then(|(_, seconds)| commit_date(seconds))
        }
    });
    if let (Some(sha), Some(date)) = (sha, date) {
        println!("cargo:rustc-env=VERGEN_GIT_SHA={sha}");
        println!("cargo:rustc-env=VERGEN_GIT_COMMIT_DATE={date}");
    }
}
