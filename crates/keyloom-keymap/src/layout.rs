use serde::Deserialize;

use crate::error::LayoutError;

/// One key from a QMK `info.json` layout, in array order.
#[derive(Debug, Clone, PartialEq)]
pub struct PhysicalKey {
    pub legend: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub rotation_deg: f32,
    pub origin_x: f32,
    pub origin_y: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhysicalLayout {
    keys: Vec<PhysicalKey>,
}

impl PhysicalLayout {
    pub fn parse(json: &str) -> Result<Self, LayoutError> {
        let file: InfoFile =
            serde_json::from_str(json).map_err(|error| LayoutError::Json(error.to_string()))?;
        let entry = file
            .layouts
            .get("LAYOUT")
            .ok_or(LayoutError::MissingLayout)?;
        let keys = entry
            .layout
            .iter()
            .map(|key| PhysicalKey {
                legend: key.label.clone(),
                x: key.x,
                y: key.y,
                w: nonzero(key.w, 1.0),
                h: nonzero(key.h, 1.0),
                rotation_deg: key.r,
                origin_x: key.rx,
                origin_y: key.ry,
            })
            .collect();
        Ok(Self { keys })
    }

    #[must_use]
    pub fn keys(&self) -> &[PhysicalKey] {
        &self.keys
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// Center of the key after KLE rotation. Y grows downward. Positive
    /// rotation is clockwise, which is how `info.json` records the thumbs.
    #[must_use]
    pub fn key_center(&self, index: usize) -> Option<(f32, f32)> {
        let key = self.keys.get(index)?;
        let center = (key.x + key.w / 2.0, key.y + key.h / 2.0);
        Some(rotate_clockwise(
            center,
            (key.origin_x, key.origin_y),
            key.rotation_deg,
        ))
    }

    /// Corners in key units of the key's rotated physical rectangle, in order:
    /// top-left, top-right, bottom-right, bottom-left in the unrotated key frame,
    /// carried through the KLE rotation around `(origin_x, origin_y)`.
    #[must_use]
    pub fn key_corners(&self, index: usize) -> Option<[(f32, f32); 4]> {
        let key = self.keys.get(index)?;
        let corners = [
            (key.x, key.y),
            (key.x + key.w, key.y),
            (key.x + key.w, key.y + key.h),
            (key.x, key.y + key.h),
        ];
        Some(
            corners.map(|corner| {
                rotate_clockwise(corner, (key.origin_x, key.origin_y), key.rotation_deg)
            }),
        )
    }

    /// The key under a point in key units. Overlapping thumbs pick the key
    /// whose center is closer to the point.
    #[must_use]
    pub fn hit_test(&self, x: f32, y: f32) -> Option<usize> {
        let mut found = None;
        let mut best = f32::MAX;
        for (index, key) in self.keys.iter().enumerate() {
            let local = rotate_clockwise((x, y), (key.origin_x, key.origin_y), -key.rotation_deg);
            let inside = local.0 >= key.x
                && local.0 < key.x + key.w
                && local.1 >= key.y
                && local.1 < key.y + key.h;
            if !inside {
                continue;
            }
            let Some((cx, cy)) = self.key_center(index) else {
                continue;
            };
            let distance = (cx - x).mul_add(cx - x, (cy - y) * (cy - y));
            if distance < best {
                best = distance;
                found = Some(index);
            }
        }
        found
    }

    /// Width and height in key units, including rotated corners.
    #[must_use]
    pub fn extent(&self) -> (f32, f32) {
        let mut max_x = 0.0_f32;
        let mut max_y = 0.0_f32;
        for index in 0..self.keys.len() {
            let Some(corners) = self.key_corners(index) else {
                continue;
            };
            for point in corners {
                max_x = max_x.max(point.0);
                max_y = max_y.max(point.1);
            }
        }
        (max_x, max_y)
    }
}

fn nonzero(value: f32, fallback: f32) -> f32 {
    if value == 0.0 { fallback } else { value }
}

/// KLE/KLF rotation: positive degrees turn clockwise on screen, where Y grows
/// downward (the same direction CSS/SVG `rotate()` uses).
fn rotate_clockwise(point: (f32, f32), origin: (f32, f32), degrees: f32) -> (f32, f32) {
    if degrees == 0.0 {
        return point;
    }
    let radians = degrees.to_radians();
    let (sin, cos) = radians.sin_cos();
    let dx = point.0 - origin.0;
    let dy = point.1 - origin.1;
    (
        origin.0 + cos * dx - sin * dy,
        origin.1 + sin * dx + cos * dy,
    )
}

#[derive(Deserialize)]
struct InfoFile {
    layouts: std::collections::BTreeMap<String, LayoutEntry>,
}

#[derive(Deserialize)]
struct LayoutEntry {
    layout: Vec<RawKey>,
}

#[derive(Deserialize)]
struct RawKey {
    label: String,
    x: f32,
    y: f32,
    #[serde(default)]
    w: f32,
    #[serde(default)]
    h: f32,
    #[serde(default)]
    r: f32,
    #[serde(default)]
    rx: f32,
    #[serde(default)]
    ry: f32,
}

#[cfg(test)]
mod tests {
    use super::{PhysicalLayout, rotate_clockwise};

    #[test]
    fn rotated_thumb_center_stays_on_that_key() {
        let json = include_str!("../../../fixtures/adv360/info.json");
        let layout = PhysicalLayout::parse(json).unwrap();
        assert_eq!(layout.len(), 76);
        let index = layout
            .keys()
            .iter()
            .position(|key| key.legend == "LCtrl")
            .unwrap();
        let key = &layout.keys()[index];
        assert!((key.rotation_deg - 15.0).abs() < f32::EPSILON);
        let center = layout.key_center(index).unwrap();
        // KLE positive rotation is clockwise on screen (Y down). The left thumb
        // cluster hangs below the main rows; it must not tilt upward into them.
        assert!((center.0 - 7.052).abs() < 0.01, "x {}", center.0);
        assert!((center.1 - 5.001).abs() < 0.01, "y {}", center.1);
        assert_eq!(layout.hit_test(center.0, center.1), Some(index));
        for (other, _) in layout.keys().iter().enumerate() {
            let point = layout.key_center(other).unwrap();
            assert_eq!(layout.hit_test(point.0, point.1), Some(other));
        }
        assert_eq!(layout.hit_test(-1.0, -1.0), None);

        // A point inside the rotated shape but outside its upright bounding box
        // still hits the rotated thumb.
        let rotated = rotate_clockwise(
            (key.x + key.w - 0.05, key.y + 0.1),
            (key.origin_x, key.origin_y),
            key.rotation_deg,
        );
        assert_eq!(layout.hit_test(rotated.0, rotated.1), Some(index));
    }

    #[test]
    fn adv360_rotated_thumbs_do_not_overlap() {
        let json = include_str!("../../../fixtures/adv360/info.json");
        let layout = PhysicalLayout::parse(json).unwrap();
        let corners: Vec<[(f32, f32); 4]> = (0..layout.len())
            .map(|index| layout.key_corners(index).unwrap())
            .collect();
        for (a, first) in corners.iter().enumerate() {
            for (b, second) in corners.iter().enumerate().skip(a + 1) {
                assert!(
                    !polygons_overlap(first, second),
                    "key {a} ({}) overlaps key {b} ({})",
                    layout.keys()[a].legend,
                    layout.keys()[b].legend
                );
            }
        }

        // The two inner thumb keys (End and PgDn) belong to opposite clusters
        // and must sit apart, not on top of each other.
        let legend_center = |legend: &str| {
            let index = layout
                .keys()
                .iter()
                .position(|key| key.legend == legend)
                .unwrap();
            layout.key_center(index).unwrap()
        };
        let end = legend_center("End");
        let pgdn = legend_center("PgDn");
        assert!(
            (pgdn.0 - end.0 - 3.0).abs() < 0.01,
            "End {end:?} PgDn {pgdn:?}"
        );
        assert!((pgdn.1 - end.1).abs() < 0.01, "End {end:?} PgDn {pgdn:?}");
        let home = legend_center("Home");
        let pgup = legend_center("PgUp");
        assert!(
            (pgup.0 - home.0 - 2.48).abs() < 0.01,
            "Home {home:?} PgUp {pgup:?}"
        );
    }

    fn polygons_overlap(first: &[(f32, f32); 4], second: &[(f32, f32); 4]) -> bool {
        const EPSILON: f32 = 1e-4;
        for polygon in [first, second] {
            for corner in 0..4 {
                let (x1, y1) = polygon[corner];
                let (x2, y2) = polygon[(corner + 1) % 4];
                let (nx, ny) = (-(y2 - y1), x2 - x1);
                let projected = |points: &[(f32, f32); 4]| {
                    points
                        .iter()
                        .map(|&(x, y)| nx.mul_add(x, ny * y))
                        .fold((f32::MAX, f32::MIN), |(low, high), value| {
                            (low.min(value), high.max(value))
                        })
                };
                let (first_low, first_high) = projected(first);
                let (second_low, second_high) = projected(second);
                if first_low.max(second_low) >= first_high.min(second_high) - EPSILON {
                    return false;
                }
            }
        }
        true
    }
}
