//! File commands that share the keymap crate with the window.
//!
//! Exit 0 means the command finished. Exit 1 means the keymap, the edit, or
//! a file failed. Exit 2 means the command line was wrong. `--json` prints
//! one JSON document on stdout either way. `--dry-run` skips every write.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use keyloom_keymap::{KeymapFile, PhysicalLayout, key_label};
use serde_json::{Value, json};

use crate::picture;

const USAGE: &str = "\
usage:
  keyloom
  keyloom <file.keymap>
  keyloom inspect <file.keymap>
  keyloom get <file.keymap> --layer <n> --key <pos|name>
  keyloom set <file.keymap> --layer <n> --key <pos|name> --binding <text>
  keyloom diff <file.keymap> [keymap.json]
  keyloom validate <file.keymap>
  keyloom render <file.keymap> --out <layout.svg|layout.png>
  keyloom import <config-dir> [--out <file.keymap>]
  keyloom help
  keyloom --version
Flags --json and --dry-run can sit anywhere. A numeric --key is a position.
";

pub enum Launch {
    /// Open the window and ask for a keymap path.
    Ask,
    Gui(PathBuf),
    Finished {
        code: i32,
        stdout: String,
        stderr: String,
    },
}

struct CliError {
    message: String,
    code: i32,
    value: Option<Value>,
}

struct Report {
    value: Value,
    human: String,
}

enum Command {
    Help,
    Version,
    Gui(PathBuf),
    Inspect(PathBuf),
    Get {
        keymap: PathBuf,
        layer: usize,
        key: String,
    },
    Set {
        keymap: PathBuf,
        layer: usize,
        key: String,
        binding: String,
    },
    Diff {
        path: PathBuf,
        against: Option<PathBuf>,
    },
    Validate(PathBuf),
    Render {
        keymap: PathBuf,
        out: PathBuf,
    },
    Import {
        dir: PathBuf,
        out: Option<PathBuf>,
    },
}

pub fn launch(args: &[String]) -> Launch {
    let (json, dry_run, rest) = split_globals(args);
    if rest
        .iter()
        .any(|arg| arg == "--help" || arg == "-h" || arg == "help")
        && rest.len() == 1
    {
        return finish(json, Ok(help_report()));
    }
    if rest
        .iter()
        .any(|arg| arg == "--version" || arg == "-V" || arg == "version")
        && rest.len() == 1
    {
        return finish(json, Ok(version_report()));
    }
    if rest.is_empty() {
        if json {
            return finish(json, Err(usage("a keymap path or a command is required")));
        }
        return Launch::Ask;
    }
    match parse(&rest) {
        Ok(Command::Gui(path)) => Launch::Gui(path),
        Ok(command) => finish(json, perform(command, dry_run)),
        Err(error) => finish(json, Err(error)),
    }
}

fn finish(json_mode: bool, result: Result<Report, CliError>) -> Launch {
    let mut stdout = String::new();
    let mut stderr = String::new();
    let code = match result {
        Ok(report) => {
            if json_mode {
                push_json(&mut stdout, &report.value);
            } else {
                stdout.push_str(&report.human);
                if !stdout.ends_with('\n') {
                    stdout.push('\n');
                }
            }
            0
        }
        Err(error) => {
            if json_mode {
                let value = error
                    .value
                    .unwrap_or_else(|| json!({"ok": false, "error": error.message}));
                push_json(&mut stdout, &value);
            } else {
                stderr.push_str(&error.message);
                if !stderr.ends_with('\n') {
                    stderr.push('\n');
                }
            }
            error.code
        }
    };
    Launch::Finished {
        code,
        stdout,
        stderr,
    }
}

fn push_json(out: &mut String, value: &Value) {
    match serde_json::to_string_pretty(value) {
        Ok(text) => {
            out.push_str(&text);
            out.push('\n');
        }
        Err(error) => {
            let _ = writeln!(out, "{{\"ok\":false,\"error\":\"{error}\"}}");
        }
    }
}

fn help_report() -> Report {
    Report {
        value: json!({"ok": true, "command": "help", "usage": USAGE}),
        human: USAGE.to_owned(),
    }
}

fn git_sha() -> Option<&'static str> {
    match option_env!("KEYLOOM_GIT_SHA") {
        Some(sha) if !sha.is_empty() => Some(sha),
        _ => None,
    }
}

fn version_report() -> Report {
    let version = env!("CARGO_PKG_VERSION");
    let sha = git_sha();
    let human = match sha {
        Some(sha) => format!("keyloom {version} ({sha})"),
        None => format!("keyloom {version}"),
    };
    Report {
        value: json!({
            "ok": true,
            "command": "version",
            "version": version,
            "git_sha": sha,
        }),
        human,
    }
}

fn perform(command: Command, dry_run: bool) -> Result<Report, CliError> {
    match command {
        Command::Help => Ok(help_report()),
        Command::Version => Ok(version_report()),
        Command::Gui(_) => Err(failed("internal: the window is not a file command")),
        Command::Inspect(path) => inspect(&path),
        Command::Get { keymap, layer, key } => get(&keymap, layer, &key),
        Command::Set {
            keymap,
            layer,
            key,
            binding,
        } => set(&keymap, layer, &key, &binding, dry_run),
        Command::Diff { path, against } => diff(&path, against.as_deref()),
        Command::Validate(path) => validate(&path),
        Command::Render { keymap, out } => render(&keymap, &out, dry_run),
        Command::Import { dir, out } => import(&dir, out.as_deref(), dry_run),
    }
}

fn inspect(path: &Path) -> Result<Report, CliError> {
    let keymap_path = discover(path)?;
    let keymap = read_keymap(&keymap_path)?;
    let layout = read_layout(&keymap_path)?;
    let mut layers = Vec::new();
    for (index, layer) in keymap.layers().iter().enumerate() {
        let mut bindings = Vec::new();
        for key in 0..layer.len() {
            let binding = keymap.binding(index, key).unwrap_or("");
            bindings.push(json!({
                "index": key,
                "binding": binding,
                "label": key_label(binding),
            }));
        }
        layers.push(json!({
            "index": index,
            "name": layer.name(),
            "display_name": layer.display_name(),
            "reserved": layer.is_reserved(),
            "bindings": bindings,
        }));
    }
    let layout_keys = layout.as_ref().map(PhysicalLayout::len);
    let layout_matches = layout
        .as_ref()
        .map(|item| keymap.matches_layout_len(item.len()));
    let value = json!({
        "ok": true,
        "command": "inspect",
        "path": keymap_path.display().to_string(),
        "layers": layers,
        "layout_keys": layout_keys,
        "layout_matches": layout_matches,
    });
    let human = format!(
        "{}\n{} layers{}",
        keymap_path.display(),
        keymap.layers().len(),
        layout_note(layout_matches),
    );
    Ok(Report { value, human })
}

fn layout_note(matches: Option<bool>) -> String {
    match matches {
        Some(true) => ", layout matches".to_owned(),
        Some(false) => ", layout length does not match".to_owned(),
        None => String::new(),
    }
}

fn get(path: &Path, layer: usize, key: &str) -> Result<Report, CliError> {
    let keymap = read_keymap(path)?;
    let layout = read_layout(path)?;
    let index = resolve_key(&keymap, layout.as_ref(), layer, key)?;
    let binding = keymap
        .binding(layer, index)
        .ok_or_else(|| failed("that layer or key is not in the keymap"))?;
    let value = json!({
        "ok": true,
        "command": "get",
        "path": path.display().to_string(),
        "layer": layer,
        "key": index,
        "binding": binding,
        "label": key_label(binding),
    });
    let human = format!("layer {layer} key {index}\n{binding}");
    Ok(Report { value, human })
}

fn set(
    path: &Path,
    layer: usize,
    key: &str,
    binding: &str,
    dry_run: bool,
) -> Result<Report, CliError> {
    let mut keymap = read_keymap(path)?;
    let layout = read_layout(path)?;
    let index = resolve_key(&keymap, layout.as_ref(), layer, key)?;
    let before = keymap.binding(layer, index).unwrap_or("").to_owned();
    let expected = keymap.source().to_owned();
    let before_bytes = expected.len();
    keymap
        .replace_binding(layer, index, binding)
        .map_err(|error| failed(error.to_string()))?;
    let after = keymap.binding(layer, index).unwrap_or("").to_owned();
    let changed = keymap.source().len() != before_bytes || before != after;
    let wrote = if changed && !dry_run {
        keymap
            .write_if_unchanged(path, expected.as_bytes())
            .map_err(|error| {
                failed(format!(
                    "layer {layer} key {index} at {}: save failed: {error}",
                    path.display()
                ))
            })?;
        true
    } else {
        false
    };
    let value = json!({
        "ok": true,
        "command": "set",
        "path": path.display().to_string(),
        "layer": layer,
        "key": index,
        "before": before,
        "after": after,
        "changed": changed,
        "dry_run": dry_run,
        "wrote": wrote,
        "before_bytes": before_bytes,
        "after_bytes": keymap.source().len(),
    });
    let write_line = if !changed {
        "already set"
    } else if dry_run {
        "dry-run: file not written"
    } else {
        "wrote the keymap"
    };
    let human = format!("- {before}\n+ {after}\n{write_line}");
    Ok(Report { value, human })
}

fn diff(path: &Path, against: Option<&Path>) -> Result<Report, CliError> {
    let keymap_path = discover(path)?;
    let keymap = read_keymap(&keymap_path)?;
    let json_path = json_beside(&keymap_path, against);
    let Some(json_path) = json_path else {
        let value = json!({
            "ok": true,
            "command": "diff",
            "path": keymap_path.display().to_string(),
            "against": Value::Null,
            "compared": false,
            "differences": [],
        });
        return Ok(Report {
            value,
            human: "no keymap.json to compare".to_owned(),
        });
    };
    let rows = compare_json(&keymap, &json_path)?;
    let value = json!({
        "ok": true,
        "command": "diff",
        "path": keymap_path.display().to_string(),
        "against": json_path.display().to_string(),
        "compared": true,
        "differences": rows,
    });
    let human = diff_human(&value);
    Ok(Report { value, human })
}

fn diff_human(value: &Value) -> String {
    let Some(rows) = value.get("differences").and_then(Value::as_array) else {
        return "no differences".to_owned();
    };
    if rows.is_empty() {
        return "keymap and keymap.json match".to_owned();
    }
    let mut lines = Vec::new();
    for row in rows {
        let layer = row.get("layer").and_then(Value::as_u64).unwrap_or(0);
        let key = row.get("key").and_then(Value::as_u64).unwrap_or(0);
        let keymap = json_binding(row.get("keymap"));
        let other = json_binding(row.get("json"));
        lines.push(format!(
            "layer {layer} key {key}\n  keymap: {keymap}\n  json:   {other}"
        ));
    }
    lines.join("\n")
}

fn json_binding(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => "(missing)".to_owned(),
        Some(other) => other.to_string(),
    }
}

fn validate(path: &Path) -> Result<Report, CliError> {
    let keymap_path = discover(path)?;
    let keymap = read_keymap(&keymap_path)?;
    let layout = read_layout(&keymap_path)?;
    let mut problems = Vec::new();
    let layout_matches = layout
        .as_ref()
        .map(|item| keymap.matches_layout_len(item.len()));
    for layer in keymap.layers() {
        let name = layer.display_name().unwrap_or_else(|| layer.name());
        if layer.is_empty() && !layer.is_reserved() {
            problems.push(format!("{name} has no bindings"));
        } else if let Some(layout) = &layout
            && !layer.is_empty()
            && layer.len() != layout.len()
        {
            problems.push(format!(
                "{name} has {} {}, expected {} {}",
                layer.len(),
                keys_word(layer.len()),
                layout.len(),
                keys_word(layout.len())
            ));
        }
    }
    let json_matches = match json_beside(&keymap_path, None) {
        Some(json_path) => match compare_json(&keymap, &json_path) {
            Ok(rows) if rows.is_empty() => Some(true),
            Ok(_) => {
                problems.push("keymap.json does not match the keymap".to_owned());
                Some(false)
            }
            Err(error) => {
                problems.push(error.message);
                Some(false)
            }
        },
        None => None,
    };
    let ok = problems.is_empty();
    let value = json!({
        "ok": ok,
        "command": "validate",
        "path": keymap_path.display().to_string(),
        "layers": keymap.layers().len(),
        "layout_matches": layout_matches,
        "json_matches": json_matches,
        "problems": problems,
    });
    if ok {
        Ok(Report {
            value,
            human: "ok".to_owned(),
        })
    } else {
        let message = problems_text(&value);
        Err(CliError {
            message,
            code: 1,
            value: Some(value),
        })
    }
}

fn keys_word(count: usize) -> &'static str {
    if count == 1 { "key" } else { "keys" }
}

fn problems_text(value: &Value) -> String {
    value.get("problems").and_then(Value::as_array).map_or_else(
        || "validation failed".to_owned(),
        |items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("\n")
        },
    )
}

fn render(path: &Path, out: &Path, dry_run: bool) -> Result<Report, CliError> {
    let keymap = read_keymap(path)?;
    let layout = read_layout(path)?;
    let picture = picture::draw(&keymap, layout.as_ref()).map_err(failed)?;
    let format = match out.extension().and_then(|ext| ext.to_str()) {
        Some("svg") => "svg",
        Some("png") => "png",
        _ => {
            return Err(usage("render --out must end in .svg or .png"));
        }
    };
    let bytes = if format == "svg" {
        picture.svg.len()
    } else {
        picture.png.len()
    };
    let wrote = if dry_run {
        false
    } else {
        let payload: &[u8] = if format == "svg" {
            picture.svg.as_bytes()
        } else {
            &picture.png
        };
        if let Some(parent) = out.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|error| {
                failed(format!("could not create {}: {error}", parent.display()))
            })?;
        }
        std::fs::write(out, payload)
            .map_err(|error| failed(format!("could not write {}: {error}", out.display())))?;
        true
    };
    let value = json!({
        "ok": true,
        "command": "render",
        "path": path.display().to_string(),
        "out": out.display().to_string(),
        "format": format,
        "layers": keymap.layers().len(),
        "width": picture.width,
        "height": picture.height,
        "bytes": bytes,
        "dry_run": dry_run,
        "wrote": wrote,
    });
    let human = if dry_run {
        format!("dry-run: {bytes} bytes of {format}")
    } else {
        format!("wrote {}", out.display())
    };
    Ok(Report { value, human })
}

fn import(dir: &Path, out: Option<&Path>, dry_run: bool) -> Result<Report, CliError> {
    let keymap_path = discover(dir)?;
    let keymap = read_keymap(&keymap_path)?;
    let info = sibling_info(&keymap_path);
    let wrote = if let Some(out) = out {
        if dry_run {
            false
        } else {
            if let Some(parent) = out.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent).map_err(|error| {
                    failed(format!("could not create {}: {error}", parent.display()))
                })?;
            }
            std::fs::write(out, keymap.source())
                .map_err(|error| failed(format!("could not write {}: {error}", out.display())))?;
            true
        }
    } else {
        false
    };
    let value = json!({
        "ok": true,
        "command": "import",
        "keymap": keymap_path.display().to_string(),
        "info": info.as_ref().map(|path| path.display().to_string()),
        "layers": keymap.layers().len(),
        "keys": keymap.layers().first().map_or(0, keyloom_keymap::Layer::len),
        "out": out.map(|path| path.display().to_string()),
        "dry_run": dry_run,
        "wrote": wrote,
    });
    let human = match (out, dry_run, wrote) {
        (Some(out), true, _) => format!(
            "{}\ndry-run: would write {}",
            keymap_path.display(),
            out.display()
        ),
        (Some(out), false, true) => format!("{}\nwrote {}", keymap_path.display(), out.display()),
        _ => keymap_path.display().to_string(),
    };
    Ok(Report { value, human })
}

fn resolve_key(
    keymap: &KeymapFile,
    layout: Option<&PhysicalLayout>,
    layer: usize,
    key: &str,
) -> Result<usize, CliError> {
    let layer_len = keymap.layers().get(layer).map(keyloom_keymap::Layer::len);
    let Some(layer_len) = layer_len else {
        return Err(failed("that layer or key is not in the keymap"));
    };
    if let Ok(index) = key.parse::<usize>() {
        if index < layer_len {
            return Ok(index);
        }
        return Err(failed("that layer or key is not in the keymap"));
    }
    let needle = key.to_lowercase();
    let mut hits = Vec::new();
    for index in 0..layer_len {
        let binding = keymap.binding(layer, index).unwrap_or("");
        let label = key_label(binding);
        let legend = layout
            .and_then(|item| item.keys().get(index))
            .map_or("", |item| item.legend.as_str());
        let token = binding.split_whitespace().nth(1).unwrap_or("");
        let fields = [binding, label.as_str(), legend, token];
        if fields.iter().any(|field| field.to_lowercase() == needle) {
            hits.push(index);
        }
    }
    match hits.as_slice() {
        [index] => Ok(*index),
        [] => Err(failed(format!("no key named {key}"))),
        _ => Err(failed(format!("more than one key matches {key}"))),
    }
}

fn compare_json(keymap: &KeymapFile, json_path: &Path) -> Result<Vec<Value>, CliError> {
    let text = std::fs::read_to_string(json_path)
        .map_err(|error| failed(format!("could not read {}: {error}", json_path.display())))?;
    let parsed: Value = serde_json::from_str(&text)
        .map_err(|error| failed(format!("keymap.json is invalid: {error}")))?;
    let layers = json_layers(&parsed)?;
    let mut rows = Vec::new();
    let layer_count = keymap.layers().len().max(layers.len());
    for layer in 0..layer_count {
        let keymap_len = keymap
            .layers()
            .get(layer)
            .map_or(0, keyloom_keymap::Layer::len);
        let json_len = layers.get(layer).map_or(0, Vec::len);
        let keys = keymap_len.max(json_len);
        for key in 0..keys {
            let from_keymap = keymap.binding(layer, key).map(str::to_owned);
            let from_json = layers.get(layer).and_then(|row| row.get(key)).cloned();
            if from_keymap != from_json {
                rows.push(json!({
                    "layer": layer,
                    "key": key,
                    "keymap": from_keymap,
                    "json": from_json,
                }));
            }
        }
    }
    Ok(rows)
}

fn json_layers(value: &Value) -> Result<Vec<Vec<String>>, CliError> {
    let layers = value
        .get("layers")
        .or_else(|| value.get("keymap").and_then(|item| item.get("layers")))
        .and_then(Value::as_array)
        .ok_or_else(|| failed("keymap.json has no layers"))?;
    let mut out = Vec::new();
    for layer in layers {
        let bindings = if let Some(items) = layer.as_array() {
            items
        } else if let Some(items) = layer.get("bindings").and_then(Value::as_array) {
            items
        } else {
            return Err(failed("keymap.json layer is not a list of bindings"));
        };
        let mut row = Vec::new();
        for binding in bindings {
            let Some(text) = binding.as_str() else {
                return Err(failed("keymap.json binding is not text"));
            };
            row.push(text.to_owned());
        }
        out.push(row);
    }
    Ok(out)
}

fn json_beside(keymap: &Path, explicit: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = explicit {
        return Some(path.to_path_buf());
    }
    let sibling = keymap.with_file_name("keymap.json");
    sibling.is_file().then_some(sibling)
}

fn sibling_info(keymap: &Path) -> Option<PathBuf> {
    let info = keymap.with_file_name("info.json");
    info.is_file().then_some(info)
}

fn read_keymap(path: &Path) -> Result<KeymapFile, CliError> {
    if path.is_dir() {
        return Err(failed(format!("{} is a directory", path.display())));
    }
    let text = std::fs::read_to_string(path)
        .map_err(|error| failed(format!("could not read {}: {error}", path.display())))?;
    KeymapFile::parse(&text).map_err(|error| failed(error.to_string()))
}

fn read_layout(keymap: &Path) -> Result<Option<PhysicalLayout>, CliError> {
    let Some(info) = sibling_info(keymap) else {
        return Ok(None);
    };
    let text = std::fs::read_to_string(&info)
        .map_err(|error| failed(format!("could not read {}: {error}", info.display())))?;
    PhysicalLayout::parse(&text)
        .map(Some)
        .map_err(|error| failed(error.to_string()))
}

fn discover(path: &Path) -> Result<PathBuf, CliError> {
    if path.is_file() {
        return Ok(path.to_path_buf());
    }
    if !path.is_dir() {
        return Err(failed(format!("could not read {}", path.display())));
    }
    let mut found = Vec::new();
    collect_keymaps(path, 0, &mut found)?;
    found.sort();
    match found.len() {
        0 => Err(failed(format!("no .keymap file in {}", path.display()))),
        1 => Ok(found.remove(0)),
        _ => {
            let list = found
                .iter()
                .map(|item| item.display().to_string())
                .collect::<Vec<_>>()
                .join(", ");
            Err(failed(format!("more than one keymap: {list}")))
        }
    }
}

fn collect_keymaps(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) -> Result<(), CliError> {
    if depth > 3 {
        return Ok(());
    }
    let entries = std::fs::read_dir(dir)
        .map_err(|error| failed(format!("could not read {}: {error}", dir.display())))?;
    for entry in entries {
        let entry =
            entry.map_err(|error| failed(format!("could not read {}: {error}", dir.display())))?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || name == "target" {
            continue;
        }
        if path.is_dir() {
            collect_keymaps(&path, depth + 1, out)?;
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("keymap") {
            out.push(path);
        }
    }
    Ok(())
}

fn parse(args: &[String]) -> Result<Command, CliError> {
    let mut args = args.to_vec();
    let head = args.remove(0);
    if head == "help" || head == "--help" || head == "-h" {
        if args.is_empty() {
            return Ok(Command::Help);
        }
        return Err(usage("help takes no other arguments"));
    }
    if head == "version" || head == "--version" || head == "-V" {
        if args.is_empty() {
            return Ok(Command::Version);
        }
        return Err(usage("version takes no other arguments"));
    }
    match head.as_str() {
        "inspect" => Ok(Command::Inspect(one_path(&mut args, "inspect")?)),
        "get" => parse_get(&mut args),
        "set" => parse_set(&mut args),
        "diff" => parse_diff(&mut args),
        "validate" => Ok(Command::Validate(one_path(&mut args, "validate")?)),
        "render" => parse_render(&mut args),
        "import" => parse_import(&mut args),
        "studio" => Err(usage("studio get/set is not available yet")),
        other if other.starts_with('-') => Err(usage(format!("unknown flag {other}"))),
        other => {
            if args.is_empty() {
                Ok(Command::Gui(PathBuf::from(other)))
            } else {
                Err(usage(format!("unexpected arguments after {other}")))
            }
        }
    }
}

fn parse_get(args: &mut Vec<String>) -> Result<Command, CliError> {
    let layer = required(args, "--layer")?;
    let key = required(args, "--key")?;
    let keymap = one_positional(args, "get")?;
    finish_flags(args)?;
    Ok(Command::Get {
        keymap: PathBuf::from(keymap),
        layer: parse_layer(&layer)?,
        key,
    })
}

fn parse_set(args: &mut Vec<String>) -> Result<Command, CliError> {
    let layer = required(args, "--layer")?;
    let key = required(args, "--key")?;
    let binding = required(args, "--binding")?;
    let keymap = one_positional(args, "set")?;
    finish_flags(args)?;
    Ok(Command::Set {
        keymap: PathBuf::from(keymap),
        layer: parse_layer(&layer)?,
        key,
        binding,
    })
}

fn parse_diff_ordered(
    mut positionals: Vec<String>,
    against: Option<String>,
) -> Result<Command, CliError> {
    let Some(path) = pop_front(&mut positionals) else {
        return Err(usage("diff needs a keymap"));
    };
    let positional_against = pop_front(&mut positionals);
    if !positionals.is_empty() {
        return Err(usage("diff takes a keymap and an optional keymap.json"));
    }
    let against = match (against, positional_against) {
        (Some(_), Some(_)) => {
            return Err(usage(
                "pass keymap.json once, either as a path or with --against",
            ));
        }
        (Some(path), None) | (None, Some(path)) => Some(PathBuf::from(path)),
        (None, None) => None,
    };
    Ok(Command::Diff {
        path: PathBuf::from(path),
        against,
    })
}

fn parse_render(args: &mut Vec<String>) -> Result<Command, CliError> {
    let out = required(args, "--out")?;
    let keymap = one_positional(args, "render")?;
    finish_flags(args)?;
    Ok(Command::Render {
        keymap: PathBuf::from(keymap),
        out: PathBuf::from(out),
    })
}

fn parse_import(args: &mut Vec<String>) -> Result<Command, CliError> {
    let out = optional(args, "--out")?;
    let dir = one_positional(args, "import")?;
    finish_flags(args)?;
    Ok(Command::Import {
        dir: PathBuf::from(dir),
        out: out.map(PathBuf::from),
    })
}

fn pop_front(items: &mut Vec<String>) -> Option<String> {
    if items.is_empty() {
        None
    } else {
        Some(items.remove(0))
    }
}

fn parse_diff(args: &mut Vec<String>) -> Result<Command, CliError> {
    let against = optional(args, "--against")?;
    let positionals = positionals_ordered(args)?;
    parse_diff_ordered(positionals, against)
}

fn one_path(args: &mut Vec<String>, command: &str) -> Result<PathBuf, CliError> {
    let path = one_positional(args, command)?;
    finish_flags(args)?;
    Ok(PathBuf::from(path))
}

fn one_positional(args: &mut Vec<String>, command: &str) -> Result<String, CliError> {
    let items = positionals_ordered(args)?;
    if items.len() != 1 {
        return Err(usage(format!("{command} needs one path")));
    }
    items
        .into_iter()
        .next()
        .ok_or_else(|| usage(format!("{command} needs one path")))
}

fn positionals_ordered(args: &mut Vec<String>) -> Result<Vec<String>, CliError> {
    let mut paths = Vec::new();
    let index = 0;
    while index < args.len() {
        let arg = &args[index];
        if arg.starts_with('-') {
            return Err(usage(format!("unknown flag {arg}")));
        }
        paths.push(args.remove(index));
    }
    Ok(paths)
}

fn finish_flags(args: &[String]) -> Result<(), CliError> {
    if let Some(flag) = args.iter().find(|arg| arg.starts_with('-')) {
        return Err(usage(format!("unknown flag {flag}")));
    }
    if !args.is_empty() {
        return Err(usage("too many paths"));
    }
    Ok(())
}

fn required(args: &mut Vec<String>, name: &str) -> Result<String, CliError> {
    optional(args, name)?.ok_or_else(|| usage(format!("{name} is required")))
}

fn optional(args: &mut Vec<String>, name: &str) -> Result<Option<String>, CliError> {
    let mut found = None;
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if arg == name {
            let value = args
                .get(index + 1)
                .cloned()
                .ok_or_else(|| usage(format!("{name} needs a value")))?;
            if value.starts_with('-') {
                return Err(usage(format!("{name} needs a value")));
            }
            args.remove(index);
            args.remove(index);
            if found.is_some() {
                return Err(usage(format!("{name} was given twice")));
            }
            found = Some(value);
            continue;
        }
        if let Some(value) = arg.strip_prefix(&format!("{name}=")) {
            if value.is_empty() {
                return Err(usage(format!("{name} needs a value")));
            }
            let value = value.to_owned();
            args.remove(index);
            if found.is_some() {
                return Err(usage(format!("{name} was given twice")));
            }
            found = Some(value);
            continue;
        }
        index += 1;
    }
    Ok(found)
}

fn parse_layer(text: &str) -> Result<usize, CliError> {
    text.parse::<usize>()
        .map_err(|_| usage(format!("--layer must be a number, not {text}")))
}

fn split_globals(args: &[String]) -> (bool, bool, Vec<String>) {
    let mut json_mode = false;
    let mut dry_run = false;
    let mut rest = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--json" => json_mode = true,
            "--dry-run" => dry_run = true,
            _ => rest.push(arg.clone()),
        }
    }
    (json_mode, dry_run, rest)
}

fn failed(message: impl Into<String>) -> CliError {
    CliError {
        message: message.into(),
        code: 1,
        value: None,
    }
}

fn usage(message: impl Into<String>) -> CliError {
    CliError {
        message: format!("{}\n{USAGE}", message.into()),
        code: 2,
        value: None,
    }
}
