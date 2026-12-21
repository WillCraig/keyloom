//! A static picture of each keymap layer.
//!
//! Keycaps turn with the layout rotation from `info.json`, the same placement
//! the window uses; legends stay upright. SVG carries the legend as text.
//! PNG is the same shapes, for a file a browser or an agent can open.

use std::fmt::Write as _;

use keyloom_keymap::{KeymapFile, PhysicalLayout, key_label};

const UNIT: f32 = 28.0;
const GAP: f32 = 3.0;
const PAD: f32 = 16.0;
const TITLE: f32 = 22.0;
const CELL: f32 = 34.0;
const COLUMNS: usize = 10;
const MAX_EDGE: i32 = 8192;

const CANVAS: [u8; 3] = [0x14, 0x14, 0x1a];
const KEY: [u8; 3] = [0x2a, 0x28, 0x33];
const INK: &str = "#f4f0e6";

struct KeyBox {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    rotation_deg: f32,
    label: String,
}

struct Canvas {
    width: u32,
    height: u32,
    titles: Vec<(i32, i32, String)>,
    keys: Vec<KeyBox>,
}

pub struct Picture {
    pub svg: String,
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub fn draw(keymap: &KeymapFile, layout: Option<&PhysicalLayout>) -> Result<Picture, String> {
    let canvas = layout_canvas(keymap, layout)?;
    let svg = to_svg(&canvas);
    let png = to_png(&canvas)?;
    Ok(Picture {
        svg,
        png,
        width: canvas.width,
        height: canvas.height,
    })
}

fn layout_canvas(keymap: &KeymapFile, layout: Option<&PhysicalLayout>) -> Result<Canvas, String> {
    let mut titles = Vec::new();
    let mut keys = Vec::new();
    let mut width: i32 = 1;
    let mut y = snap_i32(PAD);
    for (layer_index, layer) in keymap.layers().iter().enumerate() {
        let name = layer.display_name().unwrap_or_else(|| layer.name());
        titles.push((snap_i32(PAD), y + snap_i32(14.0), name.to_owned()));
        y += snap_i32(TITLE);
        let (layer_w, layer_h, boxes) = match layout {
            Some(layout) if keymap.matches_layout_len(layout.len()) => {
                placed_keys(keymap, layout, layer_index, y)
            }
            _ => grid_keys(keymap, layer_index, y),
        };
        width = width.max(layer_w);
        y += layer_h + snap_i32(PAD);
        keys.extend(boxes);
    }
    if y < 1 {
        y = 1;
    }
    let width = u32_edge(width)?;
    let height = u32_edge(y)?;
    Ok(Canvas {
        width,
        height,
        titles,
        keys,
    })
}

fn placed_keys(
    keymap: &KeymapFile,
    layout: &PhysicalLayout,
    layer: usize,
    top: i32,
) -> (i32, i32, Vec<KeyBox>) {
    let (extent_w, extent_h) = layout.extent();
    let mut boxes = Vec::new();
    for index in 0..layout.len() {
        let Some((center_x, center_y)) = layout.key_center(index) else {
            continue;
        };
        let key = &layout.keys()[index];
        let label = keymap.binding(layer, index).map_or_default(key_label);
        let width = (key.w * UNIT - GAP).max(1.0);
        let height = (key.h * UNIT - GAP).max(1.0);
        boxes.push(KeyBox {
            x: snap_i32(PAD + center_x * UNIT - width / 2.0),
            y: top + snap_i32(center_y * UNIT - height / 2.0),
            w: snap_i32(width),
            h: snap_i32(height),
            rotation_deg: key.rotation_deg,
            label,
        });
    }
    let width = snap_i32(extent_w * UNIT + PAD * 2.0);
    let height = snap_i32(extent_h * UNIT);
    (width, height, boxes)
}

fn grid_keys(keymap: &KeymapFile, layer: usize, top: i32) -> (i32, i32, Vec<KeyBox>) {
    let count = keymap
        .layers()
        .get(layer)
        .map_or(0, keyloom_keymap::Layer::len);
    let mut boxes = Vec::new();
    for index in 0..count {
        let column = index % COLUMNS;
        let row = index / COLUMNS;
        let label = keymap.binding(layer, index).map_or_default(key_label);
        boxes.push(KeyBox {
            x: snap_i32(PAD + f32_from_usize(column) * CELL),
            y: top + snap_i32(f32_from_usize(row) * CELL),
            w: snap_i32(CELL - GAP),
            h: snap_i32(CELL - GAP),
            rotation_deg: 0.0,
            label,
        });
    }
    let rows = count.div_ceil(COLUMNS).max(1);
    let width = snap_i32(PAD * 2.0 + f32_from_usize(COLUMNS) * CELL);
    let height = snap_i32(f32_from_usize(rows) * CELL);
    (width, height, boxes)
}

fn to_svg(canvas: &Canvas) -> String {
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n",
        w = canvas.width,
        h = canvas.height,
    );
    let _ = writeln!(
        svg,
        "<rect width=\"100%\" height=\"100%\" fill=\"#{:02x}{:02x}{:02x}\"/>",
        CANVAS[0], CANVAS[1], CANVAS[2]
    );
    for (x, y, title) in &canvas.titles {
        let _ = writeln!(
            svg,
            "<text x=\"{x}\" y=\"{y}\" fill=\"{INK}\" font-family=\"sans-serif\" font-size=\"13\">{text}</text>",
            text = xml_escape(title),
        );
    }
    for key in &canvas.keys {
        let center_x = key.x + key.w / 2;
        let center_y = key.y + key.h / 2;
        if key.rotation_deg == 0.0 {
            let _ = writeln!(
                svg,
                "<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"4\" fill=\"#{r:02x}{g:02x}{b:02x}\"/>",
                x = key.x,
                y = key.y,
                w = key.w,
                h = key.h,
                r = KEY[0],
                g = KEY[1],
                b = KEY[2],
            );
        } else {
            let _ = writeln!(
                svg,
                "<g transform=\"rotate({deg} {center_x} {center_y})\">",
                deg = key.rotation_deg,
            );
            let _ = writeln!(
                svg,
                "<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"4\" fill=\"#{r:02x}{g:02x}{b:02x}\"/>",
                x = key.x,
                y = key.y,
                w = key.w,
                h = key.h,
                r = KEY[0],
                g = KEY[1],
                b = KEY[2],
            );
            svg.push_str("</g>\n");
        }
        if !key.label.is_empty() {
            let tx = center_x;
            let ty = center_y + 4;
            let _ = writeln!(
                svg,
                "<text x=\"{tx}\" y=\"{ty}\" fill=\"{INK}\" font-family=\"sans-serif\" font-size=\"11\" text-anchor=\"middle\">{text}</text>",
                text = xml_escape(&key.label),
            );
        }
    }
    svg.push_str("</svg>\n");
    svg
}

fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(character),
        }
    }
    out
}

fn to_png(canvas: &Canvas) -> Result<Vec<u8>, String> {
    let width = canvas.width;
    let height = canvas.height;
    let mut pixels = vec![0_u8; usize_from_u32(width) * usize_from_u32(height) * 3];
    fill(&mut pixels, CANVAS);
    for key in &canvas.keys {
        paint_key(&mut pixels, width, height, key, KEY);
    }
    encode_png(width, height, &pixels)
}

fn paint_key(pixels: &mut [u8], width: u32, height: u32, key: &KeyBox, color: [u8; 3]) {
    if key.rotation_deg == 0.0 {
        paint(
            pixels,
            width,
            height,
            Rect {
                x: key.x,
                y: key.y,
                w: key.w,
                h: key.h,
            },
            color,
        );
        return;
    }
    paint_turned(pixels, width, height, key, color);
}

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn paint_turned(pixels: &mut [u8], width: u32, height: u32, key: &KeyBox, color: [u8; 3]) {
    if key.w <= 0 || key.h <= 0 {
        return;
    }
    let cx = key.x as f32 + key.w as f32 / 2.0;
    let cy = key.y as f32 + key.h as f32 / 2.0;
    let half_w = key.w as f32 / 2.0;
    let half_h = key.h as f32 / 2.0;
    let (sin, cos) = key.rotation_deg.to_radians().sin_cos();
    let reach_x = cos.abs().mul_add(half_w, sin.abs() * half_h);
    let reach_y = sin.abs().mul_add(half_w, cos.abs() * half_h);
    let x0 = ((cx - reach_x).floor() as i32).max(0);
    let y0 = ((cy - reach_y).floor() as i32).max(0);
    let x1 = ((cx + reach_x).ceil() as i32).min(i32_edge(width));
    let y1 = ((cy + reach_y).ceil() as i32).min(i32_edge(height));
    let stride = usize_from_u32(width);
    for row in y0..y1 {
        let dy = row as f32 + 0.5 - cy;
        for column in x0..x1 {
            let dx = column as f32 + 0.5 - cx;
            let local_x = cos.mul_add(dx, sin * dy);
            let local_y = cos.mul_add(dy, -sin * dx);
            if local_x.abs() > half_w || local_y.abs() > half_h {
                continue;
            }
            let offset = (usize_from_i32(row) * stride + usize_from_i32(column)) * 3;
            if let Some(pixel) = pixels.get_mut(offset..offset + 3) {
                pixel.copy_from_slice(&color);
            }
        }
    }
}

fn fill(pixels: &mut [u8], color: [u8; 3]) {
    for chunk in pixels.as_chunks_mut::<3>().0 {
        *chunk = color;
    }
}

#[derive(Clone, Copy)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

fn paint(pixels: &mut [u8], width: u32, height: u32, rect: Rect, color: [u8; 3]) {
    if rect.w <= 0 || rect.h <= 0 {
        return;
    }
    let x0 = rect.x.max(0);
    let y0 = rect.y.max(0);
    let x1 = rect.x.saturating_add(rect.w).min(i32_edge(width));
    let y1 = rect.y.saturating_add(rect.h).min(i32_edge(height));
    let stride = usize_from_u32(width);
    for row in y0..y1 {
        for column in x0..x1 {
            let offset = (usize_from_i32(row) * stride + usize_from_i32(column)) * 3;
            if let Some(pixel) = pixels.get_mut(offset..offset + 3) {
                pixel.copy_from_slice(&color);
            }
        }
    }
}

fn encode_png(width: u32, height: u32, pixels: &[u8]) -> Result<Vec<u8>, String> {
    let stride = usize_from_u32(width) * 3;
    let mut raw = Vec::with_capacity((stride + 1) * usize_from_u32(height));
    for row in 0..usize_from_u32(height) {
        raw.push(0);
        let start = row * stride;
        let end = start + stride;
        let Some(scan) = pixels.get(start..end) else {
            return Err("render image was shorter than its size".to_owned());
        };
        raw.extend_from_slice(scan);
    }
    let mut png = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    png.extend(chunk(*b"IHDR", &ihdr));
    png.extend(chunk(*b"IDAT", &zlib_store(&raw)));
    png.extend(chunk(*b"IEND", &[]));
    Ok(png)
}

fn chunk(kind: [u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + data.len());
    out.extend_from_slice(&u32_len(data.len()).to_be_bytes());
    out.extend_from_slice(&kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[4..]);
    out.extend_from_slice(&crc.to_be_bytes());
    out
}

fn zlib_store(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let mut index = 0;
    if data.is_empty() {
        out.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]);
    }
    while index < data.len() {
        let end = (index + 65535).min(data.len());
        let block = &data[index..end];
        let finished = end == data.len();
        out.push(u8::from(finished));
        let len = u16_len(block.len());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(block);
        index = end;
    }
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

fn adler32(data: &[u8]) -> u32 {
    let mut a = 1_u32;
    let mut b = 0_u32;
    for byte in data {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = if crc & 1 == 1 { 0xEDB8_8320 } else { 0 };
            crc = (crc >> 1) ^ mask;
        }
    }
    !crc
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn snap_i32(value: f32) -> i32 {
    if !value.is_finite() {
        return 0;
    }
    value.clamp(-8192.0, 8192.0).round() as i32
}

fn u32_edge(value: i32) -> Result<u32, String> {
    if !(1..=MAX_EDGE).contains(&value) {
        return Err("the layout is too large to render".to_owned());
    }
    u32::try_from(value).map_err(|_| "the layout is too large to render".to_owned())
}

fn i32_edge(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(MAX_EDGE)
}

fn u32_len(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

fn u16_len(len: usize) -> u16 {
    u16::try_from(len).unwrap_or(u16::MAX)
}

fn usize_from_u32(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

fn usize_from_i32(value: i32) -> usize {
    usize::try_from(value).unwrap_or(0)
}

fn f32_from_usize(value: usize) -> f32 {
    u16::try_from(value).map_or(8192.0, f32::from)
}

#[cfg(test)]
mod tests {
    use super::{adler32, crc32, draw, usize_from_u32};
    use keyloom_keymap::{KeymapFile, PhysicalLayout};

    #[test]
    fn adler_and_crc_match_known_vectors() {
        assert_eq!(adler32(b""), 1);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn one_key_is_an_svg_and_a_png_of_that_key() {
        let keymap = KeymapFile::parse(
            "/ { keymap { compatible = \"zmk,keymap\"; base { bindings = < &kp Q >; }; }; };",
        )
        .expect("parse");
        let layout = PhysicalLayout::parse(
            r#"{"layouts":{"LAYOUT":{"layout":[{"label":"Q","x":0,"y":0,"w":1,"h":1}]}}}"#,
        )
        .expect("layout");
        let picture = draw(&keymap, Some(&layout)).expect("draw");
        assert!(picture.svg.contains("<svg"));
        assert!(picture.svg.contains(">Q</text>"));
        assert!(picture.svg.contains("#2a2833"));
        assert!(picture.png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let (width, height, pixels) = stored_inflate(&picture.png).expect("png");
        assert_eq!((width, height), (picture.width, picture.height));
        let painted = pixels
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|pixel| **pixel == [0x2a, 0x28, 0x33])
            .count();
        assert!(painted > 20, "key pixels {painted}");
    }

    #[test]
    fn rotated_key_turns_its_box_but_keeps_the_legend_upright() {
        let keymap = KeymapFile::parse(
            "/ { keymap { compatible = \"zmk,keymap\"; base { bindings = < &kp Q >; }; }; };",
        )
        .expect("parse");
        let layout = PhysicalLayout::parse(
            r#"{"layouts":{"LAYOUT":{"layout":[{"label":"Q","x":1,"y":1,"w":1,"h":1,"r":20,"rx":1.5,"ry":1.5}]}}}"#,
        )
        .expect("layout");
        let picture = draw(&keymap, Some(&layout)).expect("draw");
        assert!(picture.svg.contains("rotate(20 "), "{}", picture.svg);
        assert!(picture.svg.contains(">Q</text>"));
        let (width, height, pixels) = stored_inflate(&picture.png).expect("png");
        assert_eq!((width, height), (picture.width, picture.height));
        let painted = pixels
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|pixel| **pixel == [0x2a, 0x28, 0x33])
            .count();
        assert!(painted > 20, "key pixels {painted}");
    }

    fn stored_inflate(png: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
        if png.len() < 8 || &png[..8] != b"\x89PNG\r\n\x1a\n" {
            return Err("not a png".to_owned());
        }
        let mut index = 8;
        let mut width = 0_u32;
        let mut height = 0_u32;
        let mut raw = None;
        while index + 12 <= png.len() {
            let len = usize_from_u32(u32::from_be_bytes(
                png[index..index + 4].try_into().unwrap(),
            ));
            let kind = &png[index + 4..index + 8];
            let start = index + 8;
            let end = start + len;
            if end + 4 > png.len() {
                return Err("truncated png".to_owned());
            }
            let data = &png[start..end];
            if kind == b"IHDR" && data.len() >= 8 {
                width = u32::from_be_bytes(data[0..4].try_into().unwrap());
                height = u32::from_be_bytes(data[4..8].try_into().unwrap());
            }
            if kind == b"IDAT" {
                raw = Some(inflate_store(data)?);
            }
            index = end + 4;
        }
        let raw = raw.ok_or("png has no image")?;
        let stride = usize_from_u32(width) * 3;
        let mut pixels = Vec::with_capacity(stride * usize_from_u32(height));
        let mut cursor = 0;
        for _ in 0..height {
            if raw.get(cursor).copied() != Some(0) {
                return Err("png row is filtered".to_owned());
            }
            cursor += 1;
            let row_end = cursor + stride;
            pixels.extend_from_slice(raw.get(cursor..row_end).ok_or("short row")?);
            cursor = row_end;
        }
        Ok((width, height, pixels))
    }

    fn inflate_store(zlib: &[u8]) -> Result<Vec<u8>, String> {
        if zlib.len() < 6 {
            return Err("short zlib".to_owned());
        }
        let mut index = 2;
        let mut out = Vec::new();
        loop {
            let header = *zlib.get(index).ok_or("truncated deflate")?;
            index += 1;
            let len = usize::from(u16::from_le_bytes(
                zlib.get(index..index + 2)
                    .ok_or("truncated len")?
                    .try_into()
                    .unwrap(),
            ));
            index += 4;
            let end = index + len;
            out.extend_from_slice(zlib.get(index..end).ok_or("truncated block")?);
            index = end;
            if header & 1 == 1 {
                break;
            }
        }
        Ok(out)
    }
}
