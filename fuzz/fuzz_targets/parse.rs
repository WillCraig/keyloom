#![no_main]

use keyloom_keymap::KeymapFile;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(mut keymap) = KeymapFile::parse(text) else {
        return;
    };
    let _ = keymap.replace_binding(0, 0, "&kp A");
    let _ = keymap.layers().len();
});
