use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use keyloom::{Launch, launch};
use serde_json::Value;

const TINY: &str = r#"/ {
    keymap {
        compatible = "zmk,keymap";
        default_layer {
            display-name = "Base";
            bindings = <
                &kp EQUAL &kp N
            >;
        };
    };
};
"#;

fn args(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| (*part).to_owned()).collect()
}

fn run(parts: &[&str]) -> (i32, String, String) {
    match launch(&args(parts)) {
        Launch::Ask | Launch::Gui(_) => panic!("expected a file command"),
        Launch::Finished {
            code,
            stdout,
            stderr,
        } => (code, stdout, stderr),
    }
}

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "keyloom-cli-{label}-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn write_tiny(dir: &Path) -> PathBuf {
    let path = dir.join("board.keymap");
    std::fs::write(&path, TINY).expect("keymap");
    path
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

fn redact_path(text: &str, path: &Path, token: &str) -> String {
    let shown = path.display().to_string();
    // serde_json writes each backslash as two characters, and Windows
    // `display` uses backslashes. Snapshots keep the forward-slash form.
    let escaped = shown.replace('\\', "\\\\");
    text.replace(&format!("{escaped}\\\\"), &format!("{token}/"))
        .replace(&format!("{escaped}/"), &format!("{token}/"))
        .replace(&escaped, token)
        .replace(&format!("{shown}\\"), &format!("{token}/"))
        .replace(&format!("{shown}/"), &format!("{token}/"))
        .replace(&shown, token)
}

fn redact(text: &str, path: &Path) -> String {
    redact_path(text, path, "KEYMAP")
}

#[test]
fn redaction_hides_json_escaped_windows_paths() {
    let path = Path::new(r"C:\Users\RUNNER~1\Temp\board.keymap");
    let shown = path.display().to_string().replace('\\', "\\\\");
    let stdout = format!(r#"{{"path": "{shown}"}}"#);
    assert_eq!(redact(&stdout, path), r#"{"path": "KEYMAP"}"#);

    let dir = Path::new(r"C:\Users\RUNNER~1\Temp\keyloom-cli-diff");
    let escaped = dir.display().to_string().replace('\\', "\\\\");
    let diff = format!(
        "{{\"path\": \"{escaped}\\\\board.keymap\", \"against\": \"{escaped}\\\\keymap.json\"}}"
    );
    assert_eq!(
        redact_path(&diff, dir, "DIR"),
        "{\"path\": \"DIR/board.keymap\", \"against\": \"DIR/keymap.json\"}"
    );
}

#[test]
fn help_and_usage_have_stable_exit_codes() {
    let (code, stdout, stderr) = run(&["help"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("keyloom inspect"));
    assert_eq!(stderr, "");

    let (code, stdout, stderr) = run(&["--json", "--help"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("\"command\": \"help\""));
    assert_eq!(stderr, "");

    match launch(&args(&[])) {
        Launch::Ask => {}
        Launch::Gui(path) => panic!("bare keyloom opened {}", path.display()),
        Launch::Finished {
            code,
            stdout,
            stderr,
        } => panic!("bare keyloom exited {code}\n{stdout}\n{stderr}"),
    }

    let (code, stdout, _) = run(&["--json"]);
    assert_eq!(code, 2);
    assert!(stdout.contains("\"ok\": false"));

    let (code, _, stderr) = run(&["studio", "get"]);
    assert_eq!(code, 2);
    assert!(stderr.contains("not available yet"));
}

#[test]
fn version_reports_the_git_derived_version() {
    for spelling in ["--version", "-V", "version"] {
        let (code, stdout, stderr) = run(&[spelling]);
        assert_eq!(code, 0, "{spelling}\n{stderr}");
        assert_eq!(stderr, "");
        assert!(
            stdout.starts_with(&format!("keyloom {}", keyloom::VERSION)),
            "{spelling}\n{stdout}"
        );
    }

    let (code, stdout, stderr) = run(&["--json", "--version"]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stderr, "");
    let value: Value = serde_json::from_str(&stdout).expect("version json");
    assert_eq!(value["ok"], true);
    assert_eq!(value["command"], "version");
    assert_eq!(value["version"], keyloom::VERSION);
    match &value["git_sha"] {
        Value::Null => {}
        Value::String(sha) => {
            assert!(sha.len() >= 7, "short sha: {sha}");
            assert!(
                sha.chars().all(|ch| ch.is_ascii_hexdigit()),
                "short sha: {sha}"
            );
            let (code, stdout, _) = run(&["--version"]);
            assert_eq!(code, 0);
            assert!(stdout.contains(sha.as_str()), "{stdout}");
        }
        other => panic!("git_sha is neither a string nor null: {other}"),
    }

    // MAJOR.MINOR.PATCH, or the marked fallback without git history.
    let version = keyloom::VERSION;
    let parts: Vec<&str> = version.split('.').collect();
    assert_eq!(parts.len(), 3, "version {version} is not MAJOR.MINOR.PATCH");
    assert!(
        parts
            .iter()
            .all(|part| part.parse::<u32>().is_ok() || *part == "0+unknown")
    );

    for argv in [&["--version", "extra"][..], &["version", "extra"][..]] {
        let (code, _, stderr) = run(argv);
        assert_eq!(code, 2, "{argv:?}\n{stderr}");
        assert!(
            stderr.contains("version takes no other arguments"),
            "{stderr}"
        );
    }
    let (code, stdout, _) = run(&["version", "extra", "--json"]);
    assert_eq!(code, 2);
    assert!(stdout.contains("\"ok\": false"), "{stdout}");
}

#[test]
fn a_keymap_path_opens_the_window_command() {
    let dir = temp_dir("gui");
    let path = write_tiny(&dir);
    match launch(&args(&[path.to_str().expect("utf8")])) {
        Launch::Gui(got) => assert_eq!(got, path),
        Launch::Ask => panic!("a keymap path asked for a path"),
        Launch::Finished { stdout, stderr, .. } => {
            panic!("gui became a command\n{stdout}\n{stderr}")
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn inspect_json_schema() {
    let dir = temp_dir("inspect");
    let path = write_tiny(&dir);
    let (code, stdout, stderr) = run(&["inspect", path.to_str().expect("utf8"), "--json"]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stderr, "");
    insta::assert_snapshot!(redact(&stdout, &path));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn get_by_position_and_by_name() {
    let dir = temp_dir("get");
    let path = write_tiny(&dir);
    let path = path.to_str().expect("utf8");
    let (code, stdout, _) = run(&["get", path, "--layer", "0", "--key", "0", "--json"]);
    assert_eq!(code, 0);
    insta::assert_snapshot!("get_by_position", redact(&stdout, Path::new(path)));

    let (code, stdout, _) = run(&["get", path, "--key", "=", "--layer", "0", "--json"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("\"binding\": \"&kp EQUAL\""));

    let (code, stdout, _) = run(&["get", path, "--layer", "0", "--key", "EQUAL", "--json"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("\"key\": 0"));

    let (code, _, stderr) = run(&["get", path, "--layer", "3", "--key", "0"]);
    assert_eq!(code, 1);
    assert!(stderr.contains("not in the keymap"));
    let _ = std::fs::remove_dir_all(Path::new(path).parent().expect("parent"));
}

#[test]
fn set_is_byte_stable_and_dry_run_does_not_write() {
    let dir = temp_dir("set");
    let source = std::fs::read_to_string(fixture("adv360/stock.keymap")).expect("stock");
    let path = dir.join("adv360.keymap");
    std::fs::write(&path, &source).expect("copy");
    std::fs::write(
        dir.join("info.json"),
        std::fs::read(fixture("adv360/info.json")).expect("info"),
    )
    .expect("info");
    let path_str = path.to_str().expect("utf8");

    let (code, stdout, stderr) = run(&[
        "set",
        path_str,
        "--layer",
        "0",
        "--key",
        "0",
        "--binding",
        "&kp Q",
        "--dry-run",
        "--json",
    ]);
    assert_eq!(code, 0, "{stderr}\n{stdout}");
    assert!(stdout.contains("\"dry_run\": true"));
    assert!(stdout.contains("\"wrote\": false"));
    assert_eq!(std::fs::read_to_string(&path).expect("still"), source);

    let (code, _, stderr) = run(&[
        "set",
        path_str,
        "--layer",
        "0",
        "--key",
        "0",
        "--binding",
        "&kp Q;",
    ]);
    assert_eq!(code, 1);
    assert!(stderr.contains("binding"));
    assert_eq!(std::fs::read_to_string(&path).expect("untouched"), source);

    let (code, stdout, stderr) = run(&[
        "--json",
        "set",
        path_str,
        "--binding",
        "&kp Q",
        "--layer",
        "0",
        "--key",
        "0",
    ]);
    assert_eq!(code, 0, "{stderr}\n{stdout}");
    insta::assert_snapshot!("set_json", redact(&stdout, &path));
    let saved = std::fs::read_to_string(&path).expect("saved");
    let (start, end_before, end_after) = changed_ends(&source, &saved);
    assert!(source[..start].ends_with("&kp "));
    assert_eq!(&source[start..end_before], "EQUAL");
    assert_eq!(&saved[start..end_after], "Q");
    assert!(saved.contains("#include <behaviors.dtsi>"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn diff_and_validate_compare_keymap_json() {
    let dir = temp_dir("diff");
    let path = write_tiny(&dir);
    let (code, stdout, _) = run(&["diff", path.to_str().expect("utf8")]);
    assert_eq!(code, 0);
    assert!(stdout.contains("no keymap.json"));

    let (code, stdout, _) = run(&["validate", path.to_str().expect("utf8"), "--json"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("\"json_matches\": null"));
    assert!(stdout.contains("\"ok\": true"));

    std::fs::write(dir.join("keymap.json"), r#"{"layers":[["&kp Q","&kp N"]]}"#).expect("json");
    let (code, stdout, _) = run(&["diff", path.to_str().expect("utf8"), "--json"]);
    assert_eq!(code, 0);
    insta::assert_snapshot!("diff_json", redact_path(&stdout, &dir, "DIR"));

    let (code, stdout, stderr) = run(&["validate", path.to_str().expect("utf8"), "--json"]);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert!(stdout.contains("does not match"));
    assert_eq!(stderr, "");

    std::fs::write(
        dir.join("keymap.json"),
        r#"{"keymap":{"layers":[{"bindings":["&kp EQUAL","&kp N"]}]}}"#,
    )
    .expect("json");
    let (code, stdout, _) = run(&["validate", "--json", path.to_str().expect("utf8")]);
    assert_eq!(code, 0);
    assert!(stdout.contains("\"json_matches\": true"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn render_writes_svg_and_png_unless_dry_run() {
    let dir = temp_dir("render");
    let path = write_tiny(&dir);
    let svg = dir.join("layout.svg");
    let png = dir.join("layout.png");
    let (code, stdout, stderr) = run(&[
        "render",
        path.to_str().expect("utf8"),
        "--out",
        svg.to_str().expect("utf8"),
        "--dry-run",
        "--json",
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("\"wrote\": false"));
    assert!(!svg.exists());

    let (code, _, stderr) = run(&[
        "render",
        path.to_str().expect("utf8"),
        "--out",
        svg.to_str().expect("utf8"),
    ]);
    assert_eq!(code, 0, "{stderr}");
    let svg_text = std::fs::read_to_string(&svg).expect("svg");
    assert!(svg_text.contains("<svg"));
    assert!(svg_text.contains(">Q</text>") || svg_text.contains(">=</text>"));

    let (code, stdout, stderr) = run(&[
        "render",
        path.to_str().expect("utf8"),
        "--out",
        png.to_str().expect("utf8"),
        "--json",
    ]);
    assert_eq!(code, 0, "{stderr}\n{stdout}");
    let bytes = std::fs::read(&png).expect("png");
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    insta::assert_snapshot!("render_json", redact_path(&stdout, &dir, "DIR"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn import_finds_one_keymap_and_refuses_two() {
    let dir = temp_dir("import");
    let path = write_tiny(&dir);
    let out = dir.join("copy.keymap");
    let (code, stdout, stderr) = run(&[
        "import",
        dir.to_str().expect("utf8"),
        "--out",
        out.to_str().expect("utf8"),
        "--dry-run",
        "--json",
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("\"wrote\": false"));
    assert!(!out.exists());

    let (code, _, stderr) = run(&[
        "import",
        dir.to_str().expect("utf8"),
        "--out",
        out.to_str().expect("utf8"),
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(std::fs::read_to_string(&out).expect("copy"), TINY);

    let (code, _, stderr) = run(&["import", fixture("adv360").to_str().expect("utf8")]);
    assert_eq!(code, 1);
    assert!(stderr.contains("more than one keymap"));

    let (code, stdout, _) = run(&["inspect", path.to_str().expect("utf8")]);
    assert_eq!(code, 0);
    assert!(stdout.contains("1 layers"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn every_subcommand_runs_on_adv360_and_the_corpus() {
    for name in [
        "adv360/stock.keymap",
        "adv360/mouse.keymap",
        "corpus/corne.keymap",
        "corpus/cradio.keymap",
        "corpus/kyria.keymap",
        "corpus/lily58.keymap",
        "corpus/sofle.keymap",
        "synthetic/defines.keymap",
    ] {
        let dir = temp_dir(&name.replace('/', "-"));
        let source = std::fs::read(fixture(name)).expect(name);
        let path = dir.join("board.keymap");
        std::fs::write(&path, &source).expect("copy");
        if name.starts_with("adv360/") {
            std::fs::write(
                dir.join("info.json"),
                std::fs::read(fixture("adv360/info.json")).expect("info"),
            )
            .expect("info");
        }
        let path_str = path.to_str().expect("utf8");
        let svg = dir.join("layout.svg");
        let svg_str = svg.to_str().expect("utf8");
        let dir_str = dir.to_str().expect("utf8");
        let cases: &[(&[&str], &str)] = &[
            (&["inspect", path_str, "--json"], "\"command\": \"inspect\""),
            (
                &["get", path_str, "--layer", "0", "--key", "0", "--json"],
                "\"binding\"",
            ),
            (
                &[
                    "set",
                    path_str,
                    "--layer",
                    "0",
                    "--key",
                    "0",
                    "--binding",
                    "&kp Q",
                    "--dry-run",
                    "--json",
                ],
                "\"dry_run\": true",
            ),
            (&["diff", path_str, "--json"], "\"command\": \"diff\""),
            (&["validate", path_str, "--json"], "\"ok\": true"),
            (
                &["render", path_str, "--out", svg_str, "--dry-run", "--json"],
                "\"wrote\": false",
            ),
            (
                &["import", dir_str, "--dry-run", "--json"],
                "\"command\": \"import\"",
            ),
        ];
        for (argv, needle) in cases {
            let (code, stdout, stderr) = spawn(argv);
            assert_eq!(code, 0, "{name} {argv:?}\n{stderr}\n{stdout}");
            assert!(
                stdout.contains(needle),
                "{name} {argv:?} missing {needle}\n{stdout}"
            );
        }
        assert_eq!(std::fs::read(&path).expect("untouched"), source);
        assert!(!svg.exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn validate_accepts_the_fixture_corpus() {
    for name in [
        "adv360/stock.keymap",
        "adv360/mouse.keymap",
        "corpus/corne.keymap",
        "corpus/cradio.keymap",
        "corpus/kyria.keymap",
        "corpus/lily58.keymap",
        "corpus/sofle.keymap",
        "synthetic/defines.keymap",
    ] {
        let (code, stdout, stderr) = run(&["validate", fixture(name).to_str().expect("utf8")]);
        assert_eq!(code, 0, "{name}\n{stderr}\n{stdout}");
        assert_eq!(stdout.trim(), "ok");
    }
}

#[test]
fn validate_rejects_a_layer_with_no_bindings() {
    let dir = temp_dir("no-bindings");
    let path = dir.join("board.keymap");
    std::fs::write(
        &path,
        std::fs::read(fixture("synthetic/missing-bindings.keymap")).expect("fixture"),
    )
    .expect("copy");
    let path_str = path.to_str().expect("utf8");

    let (code, stdout, _) = run(&[
        "validate",
        fixture("synthetic/missing-bindings.keymap")
            .to_str()
            .expect("utf8"),
        "--json",
    ]);
    assert_eq!(code, 1, "{stdout}");
    assert!(stdout.contains("\"ok\": false"), "{stdout}");
    assert!(stdout.contains("Broken has no bindings"), "{stdout}");
    assert!(!stdout.contains("Spare has no bindings"), "{stdout}");

    std::fs::write(
        dir.join("info.json"),
        r#"{"layouts":{"LAYOUT":{"layout":[{"label":"A","x":0,"y":0},{"label":"B","x":1,"y":0}]}}}"#,
    )
    .expect("info");
    let (code, stdout, stderr) = run(&["validate", path_str, "--json"]);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert!(stdout.contains("\"layout_matches\": false"), "{stdout}");
    assert!(stdout.contains("Broken has no bindings"), "{stdout}");
    assert!(!stdout.contains("Spare has no bindings"), "{stdout}");
    assert!(!stdout.contains("Base has"), "{stdout}");

    let (code, stdout, stderr) = run(&["validate", path_str]);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert!(
        stdout.contains("Broken has no bindings") || stderr.contains("Broken has no bindings"),
        "{stdout}{stderr}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_binary_runs_every_subcommand() {
    let dir = temp_dir("e2e");
    let path = write_tiny(&dir);
    let path = path.to_str().expect("utf8");
    let svg = dir.join("layout.svg");
    let cases: &[(&[&str], i32, &str)] = &[
        (&["inspect", path, "--json"], 0, "\"command\": \"inspect\""),
        (
            &["get", path, "--layer", "0", "--key", "1", "--json"],
            0,
            "\"binding\": \"&kp N\"",
        ),
        (
            &[
                "set",
                path,
                "--layer",
                "0",
                "--key",
                "1",
                "--binding",
                "&kp W",
                "--dry-run",
            ],
            0,
            "&kp W",
        ),
        (&["diff", path], 0, "no keymap.json"),
        (&["validate", path], 0, "ok"),
        (
            &[
                "render",
                path,
                "--out",
                svg.to_str().expect("utf8"),
                "--dry-run",
            ],
            0,
            "dry-run",
        ),
        (
            &["import", dir.to_str().expect("utf8"), "--json"],
            0,
            "\"command\": \"import\"",
        ),
        (&["help"], 0, "keyloom set"),
        (&["--version"], 0, "keyloom "),
        (&["version", "--json"], 0, "\"command\": \"version\""),
    ];
    for (argv, expect, needle) in cases {
        let (code, stdout, stderr) = spawn(argv);
        assert_eq!(code, *expect, "{argv:?}\n{stderr}\n{stdout}");
        assert!(
            stdout.contains(needle),
            "{argv:?} missing {needle}\n{stdout}"
        );
    }
    assert_eq!(std::fs::read_to_string(path).expect("unchanged"), TINY);
    let _ = std::fs::remove_dir_all(dir);
}

fn spawn(argv: &[&str]) -> (i32, String, String) {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_keyloom"))
        .args(argv)
        .output()
        .expect("spawn keyloom");
    (
        output.status.code().unwrap_or(1),
        String::from_utf8(output.stdout).expect("stdout"),
        String::from_utf8(output.stderr).expect("stderr"),
    )
}

fn changed_ends(before: &str, after: &str) -> (usize, usize, usize) {
    let mut start = 0;
    for (left, right) in before.bytes().zip(after.bytes()) {
        if left != right {
            break;
        }
        start += 1;
    }
    let mut end_before = before.len();
    let mut end_after = after.len();
    while end_before > start
        && end_after > start
        && before.as_bytes()[end_before - 1] == after.as_bytes()[end_after - 1]
    {
        end_before -= 1;
        end_after -= 1;
    }
    (start, end_before, end_after)
}
