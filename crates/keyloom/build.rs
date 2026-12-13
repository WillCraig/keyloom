//! Compute `KEYLOOM_VERSION` from git at build time, and stamp the
//! short HEAD SHA into `KEYLOOM_GIT_SHA` for `--version`.
//!
//! Format is `MAJOR.MINOR.PATCH` where `MAJOR.MINOR` comes from
//! `Cargo.toml` `[workspace.package] version` and `PATCH` follows
//! `PATCH(c) = starting PATCH + count(c) - count(B)` with `count()` being
//! `git rev-list --first-parent --count` and `B` the baseline commit in
//! `[workspace.metadata.keyloom]`. A side branch (or PR merge ref) gets
//! the version it will have on landing: merge-base count + 1. See
//! `AGENTS.md` "Versioning (hard rule)" and `script/version.ts` (the
//! Bun script that must agree with this build script).
//!
//! When git history or the default-branch ref is missing (zip download,
//! shallow clone), the build still succeeds with a clearly marked
//! fallback `MAJOR.MINOR.0+unknown` (and an empty SHA stamp).
//! `bun script/version.ts --check` stays strict and fails loudly in
//! that case.

use std::path::PathBuf;
use std::process::Command;

fn run_git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8(out.stdout).ok()?;
    Some(text.trim().to_owned())
}

fn first_parent_count(commit: &str) -> Option<usize> {
    let out = run_git(&["rev-list", "--first-parent", "--count", commit])?;
    out.parse::<usize>().ok()
}

fn is_on_main_chain(commit: &str, main_ref: &str) -> Option<bool> {
    let sha = run_git(&["rev-parse", commit])?;
    let chain = run_git(&["rev-list", "--first-parent", main_ref])?;
    Some(chain.lines().any(|line| line.trim() == sha))
}

fn resolve_main_ref() -> String {
    for candidate in ["origin/main", "main"] {
        if run_git(&["rev-parse", "--verify", candidate]).is_some() {
            return candidate.to_owned();
        }
    }
    "main".to_owned()
}

fn section(text: &str, header: &str) -> Option<String> {
    let mut inside = false;
    let mut out = String::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            if trimmed == header {
                inside = true;
                continue;
            }
            if inside {
                break;
            }
        }
        if inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    if inside { Some(out) } else { None }
}

struct Baseline {
    major_minor: String,
    commit: String,
    starting_patch: u32,
}

fn read_baseline() -> Option<Baseline> {
    let text = std::fs::read_to_string("../../Cargo.toml").ok()?;
    let pkg = section(&text, "[workspace.package]")?;
    let version = toml_string(&pkg, "version")?;
    let major_minor = major_minor(&version)?;
    let meta = section(&text, "[workspace.metadata.keyloom]")?;
    let commit = toml_string(&meta, "baseline_commit")?;
    let starting_patch = toml_int(&meta, "starting_patch")?;
    Some(Baseline {
        major_minor,
        commit,
        starting_patch,
    })
}

fn toml_string(section: &str, key: &str) -> Option<String> {
    for line in section.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix(key) {
            let rest = rest.trim_start();
            if let Some(rest) = rest.strip_prefix('=') {
                let rest = rest.trim();
                if rest.starts_with('"') && rest.ends_with('"') && rest.len() >= 2 {
                    return Some(rest[1..rest.len() - 1].to_owned());
                }
            }
        }
    }
    None
}

fn toml_int(section: &str, key: &str) -> Option<u32> {
    for line in section.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix(key) {
            let rest = rest.trim_start();
            if let Some(rest) = rest.strip_prefix('=') {
                return rest.trim().parse::<u32>().ok();
            }
        }
    }
    None
}

fn major_minor(version: &str) -> Option<String> {
    let parts: Vec<&str> = version.split('.').collect();
    if parts.len() != 3 {
        return None;
    }
    if parts.iter().any(|part| part.parse::<u32>().is_err()) {
        return None;
    }
    Some(format!("{}.{}", parts[0], parts[1]))
}

fn compute_patch(starting_patch: u32, count_c: usize, count_b: usize) -> u32 {
    let count_c = u32::try_from(count_c).unwrap_or(u32::MAX);
    let count_b = u32::try_from(count_b).unwrap_or(u32::MAX);
    starting_patch.saturating_add(count_c).saturating_sub(count_b)
}

fn compute_version(
    major_minor: &str,
    starting_patch: u32,
    count_c: usize,
    count_b: usize,
) -> String {
    format!(
        "{}.{}",
        major_minor,
        compute_patch(starting_patch, count_c, count_b)
    )
}

fn resolve_version(baseline: &Baseline) -> Option<String> {
    let count_b = first_parent_count(&baseline.commit)?;
    let main_ref = resolve_main_ref();
    // HEAD on the main first-parent chain: its own version.
    if is_on_main_chain("HEAD", &main_ref) == Some(true) {
        let count_c = first_parent_count("HEAD")?;
        return Some(compute_version(
            &baseline.major_minor,
            baseline.starting_patch,
            count_c,
            count_b,
        ));
    }
    // Side branch or PR merge ref: the landing version (merge-base + 1).
    let merge_base = run_git(&["merge-base", "HEAD", &main_ref])?;
    let count_base = first_parent_count(&merge_base)?;
    Some(compute_version(
        &baseline.major_minor,
        baseline.starting_patch,
        count_base + 1,
        count_b,
    ))
}

/// Re-run when git history moves so an incremental build never goes
/// stale after a new commit or a fetch. `--git-common-dir` resolves
/// the shared dir in linked worktrees: refs and `packed-refs` live
/// there, while `HEAD` and its reflog live in the per-worktree git
/// dir. Watching the current ref (via its symbolic full name), the
/// `origin/main` ref, and `packed-refs` covers commits and fetches.
fn watch_git_refs() {
    if let Some(common) = run_git(&["rev-parse", "--path-format=absolute", "--git-common-dir"]) {
        let common = PathBuf::from(common);
        println!(
            "cargo:rerun-if-changed={}",
            common.join("packed-refs").display()
        );
        println!(
            "cargo:rerun-if-changed={}",
            common.join("refs/remotes/origin/main").display()
        );
        if let Some(reference) = run_git(&["rev-parse", "--symbolic-full-name", "HEAD"]) {
            println!(
                "cargo:rerun-if-changed={}",
                common.join(reference).display()
            );
        }
    }
    if let Some(dir) = run_git(&["rev-parse", "--path-format=absolute", "--git-dir"]) {
        let dir = PathBuf::from(dir);
        println!("cargo:rerun-if-changed={}", dir.join("HEAD").display());
        println!(
            "cargo:rerun-if-changed={}",
            dir.join("logs/HEAD").display()
        );
    }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../Cargo.toml");
    watch_git_refs();

    let version = match read_baseline() {
        Some(baseline) => match resolve_version(&baseline) {
            Some(version) => version,
            None => format!("{}.0+unknown", baseline.major_minor),
        },
        None => "0.0.0+unknown".to_owned(),
    };
    println!("cargo:rustc-env=KEYLOOM_VERSION={version}");

    // Short HEAD SHA so `--version` can name the commit; empty
    // outside a git checkout (packaged source tarball).
    let sha = run_git(&["rev-parse", "--short=7", "HEAD"]).unwrap_or_default();
    println!("cargo:rustc-env=KEYLOOM_GIT_SHA={sha}");
}
