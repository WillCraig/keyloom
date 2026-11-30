mod common;

use serde_json::Value;

fn fnv64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn render(path: &std::path::Path, out: &std::path::Path) -> Value {
    let (code, stdout, stderr) = common::run(&[
        "render",
        common::utf8(path),
        "--out",
        common::utf8(out),
        "--json",
    ]);
    assert_eq!(code, 0, "{stderr}\n{stdout}");
    serde_json::from_str(&stdout).expect("render json")
}

#[test]
fn stock_and_mouse_layouts_match_the_golden_pictures() {
    for (name, snap) in [
        ("adv360/stock.keymap", "stock"),
        ("adv360/mouse.keymap", "mouse"),
    ] {
        let (_scratch, path, _source) = common::copy_adv360(&format!("render-{snap}"), name);
        let svg_path = path.with_file_name("layout.svg");
        let png_path = path.with_file_name("layout.png");
        let svg_report = render(&path, &svg_path);
        let png_report = render(&path, &png_path);
        let svg = std::fs::read_to_string(&svg_path).expect("svg");
        let png = std::fs::read(&png_path).expect("png");

        assert!(svg.starts_with("<svg "), "{snap}");
        assert!(svg.contains(">Base</text>"), "{snap}");
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "{snap}");
        assert_eq!(svg_report["format"], "svg");
        assert_eq!(png_report["format"], "png");
        assert_eq!(svg_report["bytes"], svg.len());
        assert_eq!(png_report["bytes"], png.len());
        assert_eq!(svg_report["wrote"], true);
        assert!(png_report["width"].as_u64().unwrap_or(0) > 0);

        let manifest = format!(
            "width={}\nheight={}\nsvg_bytes={}\npng_bytes={}\npng_fnv={:016x}\n",
            png_report["width"],
            png_report["height"],
            svg.len(),
            png.len(),
            fnv64(&png),
        );
        match snap {
            "stock" => {
                insta::assert_snapshot!("stock_layout_svg", svg);
                insta::assert_snapshot!("stock_layout_png", manifest);
            }
            "mouse" => {
                insta::assert_snapshot!("mouse_layout_svg", svg);
                insta::assert_snapshot!("mouse_layout_png", manifest);
            }
            other => panic!("unknown snapshot {other}"),
        }
    }
}
