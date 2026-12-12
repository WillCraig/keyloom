//! Stamp the short git commit into the binary so `--version` can name it.
//!
//! A checkout without git (a packaged source tarball) stamps an empty
//! string, which the CLI reports as no commit known.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    let sha = git(&["rev-parse", "--short=7", "HEAD"]).unwrap_or_default();
    println!("cargo:rustc-env=KEYLOOM_GIT_SHA={sha}");
    watch_git_refs();
}

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    if text.is_empty() { None } else { Some(text) }
}

/// By default cargo reruns a build script only when a package file changes,
/// so a commit that touches no file in this package would leave the stamp
/// stale. Watching the current ref (and `packed-refs` when the ref is
/// packed) makes a new commit refresh it.
fn watch_git_refs() {
    let Some(common) = git(&["rev-parse", "--path-format=absolute", "--git-common-dir"]) else {
        return;
    };
    let common = PathBuf::from(common);
    println!(
        "cargo:rerun-if-changed={}",
        common.join("packed-refs").display()
    );
    if let Some(reference) = git(&["rev-parse", "--symbolic-full-name", "HEAD"]) {
        println!(
            "cargo:rerun-if-changed={}",
            common.join(reference).display()
        );
    }
    if let Some(dir) = git(&["rev-parse", "--path-format=absolute", "--git-dir"]) {
        println!(
            "cargo:rerun-if-changed={}",
            PathBuf::from(dir).join("HEAD").display()
        );
    }
}
