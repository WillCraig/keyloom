use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use keyloom::{Launch, launch};

pub struct Scratch {
    pub dir: PathBuf,
}

impl Scratch {
    pub fn new(label: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("keyloom-{label}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        Self { dir }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

pub fn copy_adv360(label: &str, name: &str) -> (Scratch, PathBuf, Vec<u8>) {
    let scratch = Scratch::new(label);
    let source =
        std::fs::read(fixture(name)).unwrap_or_else(|error| panic!("read {name}: {error}"));
    let path = scratch.dir.join("board.keymap");
    std::fs::write(&path, &source).expect("keymap");
    std::fs::write(
        scratch.dir.join("info.json"),
        std::fs::read(fixture("adv360/info.json")).expect("info"),
    )
    .expect("info");
    (scratch, path, source)
}

pub fn run(parts: &[&str]) -> (i32, String, String) {
    let args = parts
        .iter()
        .map(|part| (*part).to_owned())
        .collect::<Vec<_>>();
    match launch(&args) {
        Launch::Ask | Launch::Gui(_) => panic!("expected a file command: {parts:?}"),
        Launch::Finished {
            code,
            stdout,
            stderr,
        } => (code, stdout, stderr),
    }
}

pub fn utf8(path: &Path) -> &str {
    path.to_str()
        .unwrap_or_else(|| panic!("path is not utf-8: {}", path.display()))
}
