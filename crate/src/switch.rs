//! Switch families, their cut-outs and the plate-mount stabilizer cut-outs. All figures are the
//! commonly published plate dimensions; every outline is a closed polygon around its centre.

use serde_json::Value;

use crate::common::{PlanError, choice, field, number};

pub const FAMILIES: &[&str] = &["mx", "choc"];
pub const STYLES: &[&str] = &["plain", "notched"];
pub const ADJUST_RANGE: (f64, f64) = (-0.3, 0.5);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Family {
    /// MX-style: 14.0 mm square cut-out, 1.5 mm plate, 19.05 mm pitch.
    Mx,
    /// Choc-style (low profile): 13.8 mm square cut-out, 1.2 mm plate, 18 × 17 mm pitch.
    Choc,
}

impl Family {
    pub fn pitch(self) -> [f64; 2] {
        match self {
            Family::Mx => [19.05, 19.05],
            Family::Choc => [18.0, 17.0],
        }
    }

    pub fn cutout(self) -> f64 {
        match self {
            Family::Mx => 14.0,
            Family::Choc => 13.8,
        }
    }

    pub fn plate_thickness(self) -> f64 {
        match self {
            Family::Mx => 1.5,
            Family::Choc => 1.2,
        }
    }

    /// How far a mounted switch reaches below the plate's underside, pins included (mm).
    pub fn depth_below_plate(self) -> f64 {
        match self {
            Family::Mx => 8.5,
            Family::Choc => 5.5,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Family::Mx => "mx",
            Family::Choc => "choc",
        }
    }
}

/// The switch settings every entry shares.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Switch {
    pub family: Family,
    pub notched: bool,
    /// Added to every cut-out's width and height (mm): positive for a looser fit.
    pub adjust: f64,
}

impl Switch {
    pub fn cutout_size(&self) -> f64 {
        self.family.cutout() + self.adjust
    }
}

pub fn read_switch(params: &Value) -> Result<Switch, PlanError> {
    let family = match choice(params, "switch", "mx", FAMILIES)?.as_str() {
        "choc" => Family::Choc,
        _ => Family::Mx,
    };
    let notched = choice(params, "cutout_style", "plain", STYLES)? == "notched";
    if notched && family == Family::Choc {
        return Err(field(
            "cutout_style",
            "notched cut-outs are for MX-style switches; use plain for Choc-style",
        ));
    }
    let adjust = number(params, "cutout_adjust", 0.0, ADJUST_RANGE)?;
    Ok(Switch {
        family,
        notched,
        adjust,
    })
}

/// Plate thickness: `0` picks the family's own (1.5 mm MX-style, 1.2 mm Choc-style).
pub fn read_thickness(params: &Value, family: Family) -> Result<f64, PlanError> {
    let t = number(params, "plate_thickness", 0.0, (0.0, 6.0))?;
    if t == 0.0 {
        Ok(family.plate_thickness())
    } else if t < 1.0 {
        Err(field(
            "plate_thickness",
            "must be 0 (switch default) or at least 1 mm",
        ))
    } else {
        Ok(t)
    }
}

fn shift(points: &[[f64; 2]], c: [f64; 2]) -> Vec<[f64; 2]> {
    points.iter().map(|p| [c[0] + p[0], c[1] + p[1]]).collect()
}

/// The switch cut-out around `c`. Notched (MX-style only) adds a 0.8 mm deep, 3.1 mm tall
/// notch at both ends of the left and right sides, 1 mm in from the top and bottom, so the
/// switch housing can be opened while it sits in the plate.
pub fn switch_cutout(s: &Switch, c: [f64; 2]) -> Vec<[f64; 2]> {
    let h = s.cutout_size() / 2.0;
    if !s.notched {
        return shift(&[[-h, -h], [h, -h], [h, h], [-h, h]], c);
    }
    let n = h + 0.8;
    let (a, b) = (h - 1.0, h - 1.0 - 3.1);
    shift(
        &[
            [-h, -h],
            [h, -h],
            [h, -a],
            [n, -a],
            [n, -b],
            [h, -b],
            [h, b],
            [n, b],
            [n, a],
            [h, a],
            [h, h],
            [-h, h],
            [-h, a],
            [-n, a],
            [-n, b],
            [-h, b],
            [-h, -b],
            [-n, -b],
            [-n, -a],
            [-h, -a],
        ],
        c,
    )
}

/// Distance from a key's centre to each stabilizer housing for a key `width` units wide, for
/// the widths with a common plate-mount stabilizer: 2u to 2.75u (23.876 mm wire), 3u
/// (38.1 mm), 6.25u (100 mm) and 7u (114.3 mm).
pub fn stab_offset(width: f64) -> Option<f64> {
    let is = |w: f64| (width - w).abs() < 1e-6;
    if (2.0 - 1e-6..2.75 + 1e-6).contains(&width) {
        Some(11.938)
    } else if is(3.0) {
        Some(19.05)
    } else if is(6.25) {
        Some(50.0)
    } else if is(7.0) {
        Some(57.15)
    } else {
        None
    }
}

/// The cut-out of a stabilized MX-style key around its centre `c`: the switch's own cut-out, a slot
/// around each housing `off` mm to either side, and the channel that joins them for the wire.
///
/// The sizes are those of "Metal Frame Cutout Dimensions" in Cherry's MX Series datasheet, page
/// 10-4 (https://media.digikey.com/pdf/Data%20Sheets/Cherry%20PDFs/MX%20Series.pdf), in inches.
pub fn stabilized_cutout(s: &Switch, off: f64, c: [f64; 2]) -> Vec<[f64; 2]> {
    const INCH: f64 = 25.4;
    let grow = s.adjust / 2.0;
    let out = |inches: f64| inches * INCH + grow;
    let half = out(0.262 / 2.0);
    let (top, bottom) = (out(0.484 - 0.26), -out(0.26));
    let (tab, tab_bottom) = (out(0.12 / 2.0), -out(0.53 - 0.484 + 0.26));
    let (notch, notch_top, notch_bottom) = (out(0.165), out(0.11 - 0.02), -out(0.02));
    let (wire_top, wire_bottom) = if off < 15.0 {
        (out(0.484 - 0.26 - 0.032), -out(0.26 - 0.031))
    } else {
        // Drawn without a dimension: about a third of the slot's height, in the middle.
        (2.3 + grow, -2.3 - grow)
    };
    let slot = [
        [off - half, wire_bottom],
        [off - half, bottom],
        [off - tab, bottom],
        [off - tab, tab_bottom],
        [off + tab, tab_bottom],
        [off + tab, bottom],
        [off + half, bottom],
        [off + half, notch_bottom],
        [off + notch, notch_bottom],
        [off + notch, notch_top],
        [off + half, notch_top],
        [off + half, top],
        [off - half, top],
        [off - half, wire_top],
    ];
    // The switch's right side from bottom to top, with the channel leaving it in the middle.
    let right: Vec<[f64; 2]> = switch_cutout(s, [0.0, 0.0])
        .into_iter()
        .filter(|p| p[0] > 0.0)
        .collect();
    let edge_at = |y: f64| {
        right
            .windows(2)
            .find(|w| w[0][0] == w[1][0] && w[0][1] <= y && y <= w[1][1])
            .map_or(s.cutout_size() / 2.0, |w| w[0][0])
    };
    let mut side: Vec<[f64; 2]> = right.iter().copied().filter(|p| p[1] < wire_bottom).collect();
    side.push([edge_at(wire_bottom), wire_bottom]);
    side.extend(slot);
    side.push([edge_at(wire_top), wire_top]);
    side.extend(right.iter().copied().filter(|p| p[1] > wire_top));
    let left: Vec<[f64; 2]> = side.iter().rev().map(|p| [-p[0], p[1]]).collect();
    side.extend(left);
    shift(&side, c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn bbox(p: &[[f64; 2]]) -> [f64; 4] {
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for q in p {
            b = [
                b[0].min(q[0]),
                b[1].min(q[1]),
                b[2].max(q[0]),
                b[3].max(q[1]),
            ];
        }
        b
    }

    #[test]
    fn plain_cutouts_are_the_published_squares() {
        let mx = Switch {
            family: Family::Mx,
            notched: false,
            adjust: 0.0,
        };
        assert_eq!(
            bbox(&switch_cutout(&mx, [10.0, 20.0])),
            [3.0, 13.0, 17.0, 27.0]
        );
        let choc = Switch {
            family: Family::Choc,
            notched: false,
            adjust: 0.0,
        };
        let b = bbox(&switch_cutout(&choc, [0.0, 0.0]));
        assert!((b[2] - b[0] - 13.8).abs() < 1e-9);
        let loose = Switch { adjust: 0.2, ..mx };
        let b = bbox(&switch_cutout(&loose, [0.0, 0.0]));
        assert!((b[2] - b[0] - 14.2).abs() < 1e-9);
    }

    #[test]
    fn notched_cutouts_are_15_6_wide_and_14_tall() {
        let s = Switch {
            family: Family::Mx,
            notched: true,
            adjust: 0.0,
        };
        let p = switch_cutout(&s, [0.0, 0.0]);
        assert_eq!(p.len(), 20);
        let b = bbox(&p);
        assert!((b[2] - b[0] - 15.6).abs() < 1e-9);
        assert!((b[3] - b[1] - 14.0).abs() < 1e-9);
        // The notch spans 2.9 .. 6.0 mm from the centre line.
        assert!(
            p.iter()
                .any(|q| (q[0] - 7.8).abs() < 1e-9 && (q[1] - 6.0).abs() < 1e-9)
        );
        assert!(
            p.iter()
                .any(|q| (q[0] - 7.8).abs() < 1e-9 && (q[1] - 2.9).abs() < 1e-9)
        );
    }

    #[test]
    fn stabilizer_spacing_for_standard_widths() {
        assert_eq!(stab_offset(1.0), None);
        assert_eq!(stab_offset(1.75), None);
        assert_eq!(stab_offset(2.0), Some(11.938));
        assert_eq!(stab_offset(2.25), Some(11.938));
        assert_eq!(stab_offset(2.75), Some(11.938));
        assert_eq!(stab_offset(3.0), Some(19.05));
        assert_eq!(stab_offset(4.0), None);
        assert_eq!(stab_offset(6.0), None);
        assert_eq!(stab_offset(6.25), Some(50.0));
        assert_eq!(stab_offset(7.0), Some(57.15));
        assert_eq!(stab_offset(f64::NAN), None);
    }

    fn area(p: &[[f64; 2]]) -> f64 {
        let next = p.iter().cycle().skip(1);
        p.iter().zip(next).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f64>() / 2.0
    }

    #[test]
    fn stabilized_cutouts_have_the_datasheet_sizes() {
        let plain = read_switch(&json!({})).unwrap();
        let p = stabilized_cutout(&plain, 11.938, [0.0, 0.0]);
        let b = bbox(&p);
        assert!((b[2] - (11.938 + 0.165 * 25.4)).abs() < 1e-9 && (b[0] + b[2]).abs() < 1e-9);
        // The slot reaches 0.224 inch above the key's centre and, with its tab, 0.306 inch below.
        let slot: Vec<_> = p.iter().copied().filter(|q| q[0] > 8.0).collect();
        let b = bbox(&slot);
        assert!((b[3] - 0.224 * 25.4).abs() < 1e-9 && (b[1] + 0.306 * 25.4).abs() < 1e-9);
    }

    #[test]
    fn a_stabilized_cutout_is_the_switch_the_slots_and_the_channel() {
        for style in ["plain", "notched"] {
            for (off, adjust) in [(11.938, 0.0), (11.938, 0.5), (50.0, 0.0), (50.0, -0.3)] {
                let s = read_switch(&json!({"cutout_style": style, "cutout_adjust": adjust})).unwrap();
                let grow = adjust / 2.0;
                let mm = |inches: f64| inches * 25.4;
                let slot = (mm(0.262) + adjust) * (mm(0.484) + adjust)
                    + (mm(0.12) + adjust) * mm(0.046)
                    + (mm(0.165) - mm(0.131)) * (mm(0.11) + adjust);
                let (top, bottom) = if off < 15.0 {
                    (mm(0.192) + grow, mm(0.229) + grow)
                } else {
                    (2.3 + grow, 2.3 + grow)
                };
                let h = s.cutout_size() / 2.0;
                let mut channel = (top + bottom) * (off - mm(0.131) - grow - h);
                if s.notched {
                    // The part of the channel inside the switch's notches
                    let inside = |to: f64| (to - (h - 4.1)).clamp(0.0, 3.1) * 0.8;
                    channel -= inside(top) + inside(bottom);
                }
                let want = area(&switch_cutout(&s, [0.0, 0.0])) + 2.0 * (slot + channel);
                let got = area(&stabilized_cutout(&s, off, [0.0, 0.0]));
                assert!((got - want).abs() < 1e-6, "{style} {off} {adjust}: {got} vs {want}");
            }
        }
    }

    #[test]
    fn stabilized_cutouts_stay_inside_their_key() {
        let s = read_switch(&json!({"cutout_style": "notched", "cutout_adjust": 0.5})).unwrap();
        for w in [2.0, 2.25, 2.75, 3.0, 6.25, 7.0] {
            let b = bbox(&stabilized_cutout(&s, stab_offset(w).unwrap(), [0.0, 0.0]));
            assert!(b[2] < w * 19.05 / 2.0, "{w}u");
            assert!(b[1] > -19.05 / 2.0 && b[3] < 19.05 / 2.0);
        }
    }

    #[test]
    fn settings_are_read_and_checked() {
        let s = read_switch(&json!({})).unwrap();
        assert_eq!(
            s,
            Switch {
                family: Family::Mx,
                notched: false,
                adjust: 0.0
            }
        );
        let s = read_switch(&json!({"switch": "choc", "cutout_adjust": 0.1})).unwrap();
        assert_eq!(s.family, Family::Choc);
        assert!(read_switch(&json!({"switch": "choc", "cutout_style": "notched"})).is_err());
        assert!(read_switch(&json!({"switch": "alps"})).is_err());
        assert!(read_switch(&json!({"cutout_adjust": 2.0})).is_err());
        assert_eq!(read_thickness(&json!({}), Family::Mx), Ok(1.5));
        assert_eq!(
            read_thickness(&json!({"plate_thickness": 0}), Family::Choc),
            Ok(1.2)
        );
        assert_eq!(
            read_thickness(&json!({"plate_thickness": 3}), Family::Mx),
            Ok(3.0)
        );
        assert!(read_thickness(&json!({"plate_thickness": 0.5}), Family::Mx).is_err());
        assert!(read_thickness(&json!({"plate_thickness": 7}), Family::Mx).is_err());
    }
}
