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

/// One plate-mount stabilizer housing cut-out centred on `c` (the key's centre line height):
/// 6.75 mm wide, from 7.75 mm below to 4.55 mm above the key centre, with a 3 mm wide,
/// 1.2 mm deep notch at the front for the housing's foot.
pub fn stab_cutout(c: [f64; 2], adjust: f64) -> Vec<[f64; 2]> {
    let a = adjust / 2.0;
    let hw = 3.375 + a;
    let nw = 1.5 + a;
    let top = 4.55 + a;
    let bot = -7.75 - a;
    let foot = bot - 1.2;
    shift(
        &[
            [-hw, bot],
            [-nw, bot],
            [-nw, foot],
            [nw, foot],
            [nw, bot],
            [hw, bot],
            [hw, top],
            [-hw, top],
        ],
        c,
    )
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

    #[test]
    fn stabilizer_cutout_shape() {
        let p = stab_cutout([0.0, 0.0], 0.0);
        let b = bbox(&p);
        assert!((b[2] - b[0] - 6.75).abs() < 1e-9);
        assert!((b[3] - 4.55).abs() < 1e-9);
        assert!((b[1] + 8.95).abs() < 1e-9);
    }

    #[test]
    fn stabilizer_cutouts_stay_inside_their_key_and_clear_the_switch() {
        let s = Switch {
            family: Family::Mx,
            notched: true,
            adjust: 0.5,
        };
        for w in [2.0, 2.25, 2.75, 3.0, 6.25, 7.0] {
            let off = stab_offset(w).unwrap();
            let b = bbox(&stab_cutout([off, 0.0], s.adjust));
            let sw = bbox(&switch_cutout(&s, [0.0, 0.0]));
            assert!(b[0] > sw[2] + 0.2, "{w}u");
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
