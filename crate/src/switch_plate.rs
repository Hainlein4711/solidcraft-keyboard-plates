use serde_json::{Value, json};

use crate::common::{PlanError, Step, boolean, choice, field, number, object, round};
use crate::layout::{self, Layout};
use crate::plate::{Cut, Fields, Plate, mount_holes};
use crate::switch::{
    Family, Switch, read_switch, read_thickness, stab_offset, stabilized_cutout,
    switch_cutout,
};

pub const BODY: &str = "Switch plate";
pub const DEFAULT_LAYOUT: &str = "1,1,1,1,1,1|1.5,1,1,1,1.5|2,1,1,2";
const HOLE_COUNTS: &[&str] = &["none", "4", "6", "8"];
const FIELDS: Fields = Fields {
    edge: "margin",
    overlap: "layout",
    hole: "mount_hole_inset",
    radius: "corner_radius",
};

#[derive(Debug, Clone, PartialEq)]
pub struct Stabilizer {
    pub key: usize,
    pub row: usize,
    pub width: f64,
    /// Key centre, from the plate's lower-left corner (mm).
    pub centre: [f64; 2],
    /// Distance between the two housings (mm).
    pub spacing: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub layout: Layout,
    pub switch: Switch,
    pub plate: Plate,
    pub stabilizers: Vec<Stabilizer>,
    pub holes: usize,
    pub notes: Vec<String>,
}

pub fn request(params: &Value, origin_x: f64) -> Result<Request, PlanError> {
    object(params)?;
    let text = match params.get("layout") {
        None | Some(Value::Null) => DEFAULT_LAYOUT,
        Some(v) => v.as_str().ok_or_else(|| field("layout", "must be text"))?,
    };
    let layout = layout::parse(text).map_err(|reason| field("layout", reason))?;
    let switch = read_switch(params)?;
    let family = switch.family;
    let want_stabs = boolean(params, "stabilizers", true)?;
    let thickness = read_thickness(params, family)?;
    let margin = number(params, "margin", 5.0, (0.0, 40.0))?;
    let radius = number(params, "corner_radius", 2.0, (0.0, 30.0))?;
    let count: u32 = match choice(params, "mount_holes", "4", HOLE_COUNTS)?.as_str() {
        "4" => 4,
        "6" => 6,
        "8" => 8,
        _ => 0,
    };
    let hole_d = number(params, "mount_hole_diameter", 2.4, (1.0, 6.0))?;
    let inset = number(params, "mount_hole_inset", 3.0, (1.0, 30.0))?;

    let pitch = family.pitch();
    let size = [
        round(2.0 * margin + pitch[0] * layout.width),
        round(2.0 * margin + pitch[1] * layout.rows as f64),
    ];
    let corner = [origin_x, 0.0];
    let at = |p: [f64; 2]| [corner[0] + margin + p[0], corner[1] + margin + p[1]];

    let mut notes = Vec::new();
    let mut cuts = Vec::new();
    let mut stabilizers = Vec::new();
    for (i, key) in layout.keys.iter().enumerate() {
        let c = at(layout.centre(key, pitch));
        let stabilized = want_stabs && family == Family::Mx;
        let offset = stab_offset(key.width).filter(|_| stabilized);
        cuts.push(Cut::Poly(match offset {
            Some(off) => stabilized_cutout(&switch, off, c),
            None => switch_cutout(&switch, c),
        }));
        if !want_stabs || key.width < 2.0 {
            continue;
        }
        if family == Family::Choc {
            notes.push(format!(
                "Key {} ({}u) gets no stabilizer cut-out: Choc-style stabilizers mount on the PCB.",
                i + 1,
                key.width
            ));
            continue;
        }
        match offset {
            Some(off) => {
                stabilizers.push(Stabilizer {
                    key: i + 1,
                    row: key.row + 1,
                    width: key.width,
                    centre: [round(c[0] - corner[0]), round(c[1] - corner[1])],
                    spacing: round(2.0 * off),
                });
            }
            None => notes.push(format!(
                "Key {} ({}u) has no common plate-mount stabilizer size; no stabilizer cut-out made.",
                i + 1,
                key.width
            )),
        }
    }
    for h in mount_holes(count, inset, size) {
        cuts.push(Cut::Hole {
            centre: [corner[0] + h[0], corner[1] + h[1]],
            diameter: hole_d,
        });
    }
    if family == Family::Mx && (thickness - 1.5).abs() > 0.05 {
        notes.push(format!(
            "MX-style switches clip into a plate about 1.5 mm thick; at {thickness} mm they sit in the cut-outs without clipping."
        ));
    }
    if family == Family::Choc && !(1.2..=1.3).contains(&thickness) {
        notes.push(format!(
            "Choc-style switches clip into a plate 1.2 to 1.3 mm thick; at {thickness} mm they sit in the cut-outs without clipping."
        ));
    }
    let plate = Plate {
        corner,
        size,
        z: 0.0,
        thickness,
        radius,
        cuts,
    };
    plate.check(&FIELDS)?;
    Ok(Request {
        layout,
        switch,
        plate,
        stabilizers,
        holes: count as usize,
        notes,
    })
}

pub fn steps(r: &Request) -> Vec<Step> {
    r.plate.steps(0, BODY, 0)
}

pub fn reply(r: &Request, body: &str) -> Value {
    let stabs: Vec<Value> = r
        .stabilizers
        .iter()
        .map(|s| {
            json!({
                "key": s.key,
                "row": s.row,
                "width_u": s.width,
                "centre_mm": s.centre,
                "spacing_mm": s.spacing,
            })
        })
        .collect();
    let mut notes = vec![
        "Positions are measured from the plate's lower-left corner; row 1 is the top row.".to_string(),
        "Print or cut the plate flat. Try one switch first and use the cut-out fit adjustment if it is too tight or loose.".to_string(),
    ];
    notes.extend(r.notes.iter().cloned());
    json!({
        "body": body,
        "switch": r.switch.family.id(),
        "key_count": r.layout.keys.len(),
        "rows": r.layout.rows,
        "width_u": round(r.layout.width),
        "plate_size_mm": r.plate.size,
        "plate_thickness_mm": r.plate.thickness,
        "pitch_mm": r.switch.family.pitch(),
        "cutout_mm": round(r.switch.cutout_size()),
        "stabilizer_count": r.stabilizers.len(),
        "stabilizers": stabs,
        "mount_holes": r.holes,
        "notes": notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::PlanError;

    const SIXTY: &str = "1,1,1,1,1,1,1,1,1,1,1,1,1,2|1.5,1,1,1,1,1,1,1,1,1,1,1,1,1.5|\
                         1.75,1,1,1,1,1,1,1,1,1,1,1,2.25|2.25,1,1,1,1,1,1,1,1,1,1,2.75|\
                         1.25,1.25,1.25,6.25,1.25,1.25,1.25,1.25";

    fn field_of(r: Result<Request, PlanError>) -> &'static str {
        match r {
            Err(PlanError::Field { field, .. }) => field,
            Ok(_) => "ok",
        }
    }

    #[test]
    fn defaults_build_a_small_plate_with_two_stabilized_keys() {
        let r = request(&json!({}), 0.0).unwrap();
        assert_eq!(r.layout.keys.len(), 15);
        assert_eq!(r.stabilizers.len(), 2);
        assert_eq!(
            r.plate.size,
            [round(10.0 + 6.0 * 19.05), round(10.0 + 3.0 * 19.05)]
        );
        // 15 switches, two of them with their stabilizer, + 4 holes
        assert_eq!(r.plate.cuts.len(), 19);
        let s = steps(&r);
        assert_eq!(s.iter().filter(|x| x.command == "sketch.line").count(), 15);
        assert_eq!(
            s.iter()
                .filter(|x| x.command == "sketch.circle.center")
                .count(),
            4
        );
    }

    #[test]
    fn sixty_percent_with_stabilizers() {
        let r = request(&json!({"layout": SIXTY}), 50.0).unwrap();
        assert_eq!(r.layout.keys.len(), 61);
        assert_eq!(r.stabilizers.len(), 5);
        let spacing: Vec<f64> = r.stabilizers.iter().map(|s| s.spacing).collect();
        assert_eq!(spacing, [23.876, 23.876, 23.876, 23.876, 100.0]);
        assert_eq!(r.plate.size[0], round(10.0 + 15.0 * 19.05));
        let space = &r.stabilizers[4];
        assert_eq!(space.row, 5);
        // The space bar starts at 3.75u, so its centre is 5 mm + 19.05 · (3.75 + 3.125).
        assert!((space.centre[0] - (5.0 + 19.05 * 6.875)).abs() < 1e-6);
        assert!((space.centre[1] - (5.0 + 19.05 * 0.5)).abs() < 1e-6);
        let off = request(&json!({"layout": SIXTY, "stabilizers": false}), 0.0).unwrap();
        assert!(off.stabilizers.is_empty());
        assert_eq!(off.plate.cuts.len(), 61 + 4);
    }

    #[test]
    fn switch_centres_follow_the_pitch() {
        let r = request(
            &json!({"layout": "1,2|0.5:1", "mount_holes": "none", "margin": 4, "stabilizers": false}),
            10.0,
        )
        .unwrap();
        let centres: Vec<[f64; 2]> = r
            .plate
            .cuts
            .iter()
            .filter_map(|c| match c {
                Cut::Poly(p) if p.len() == 4 => {
                    Some([(p[0][0] + p[2][0]) / 2.0, (p[0][1] + p[2][1]) / 2.0])
                }
                _ => None,
            })
            .collect();
        let p = 19.05;
        let want = [
            [10.0 + 4.0 + p * 0.5, 4.0 + p * 1.5],
            [10.0 + 4.0 + p * 2.0, 4.0 + p * 1.5],
            [10.0 + 4.0 + p * 1.0, 4.0 + p * 0.5],
        ];
        for (c, w) in centres.iter().zip(want) {
            assert!(
                (c[0] - w[0]).abs() < 1e-9 && (c[1] - w[1]).abs() < 1e-9,
                "{c:?} vs {w:?}"
            );
        }
    }

    #[test]
    fn choc_uses_its_own_pitch_and_skips_stabilizers() {
        let r = request(&json!({"layout": "1,1,1|2,1", "switch": "choc"}), 0.0).unwrap();
        assert_eq!(r.plate.size, [10.0 + 54.0, 10.0 + 34.0]);
        assert_eq!(r.plate.thickness, 1.2);
        assert!(r.stabilizers.is_empty());
        assert!(r.notes.iter().any(|n| n.contains("PCB")));
    }

    #[test]
    fn unusual_wide_keys_get_a_note() {
        let r = request(&json!({"layout": "4,1"}), 0.0).unwrap();
        assert!(r.stabilizers.is_empty());
        assert!(r.notes.iter().any(|n| n.contains("4u")));
    }

    #[test]
    fn bad_values_name_their_field() {
        assert_eq!(field_of(request(&json!({"layout": ""}), 0.0)), "layout");
        assert_eq!(field_of(request(&json!({"layout": 5}), 0.0)), "layout");
        assert_eq!(field_of(request(&json!({"layout": "1,x"}), 0.0)), "layout");
        let many = vec!["1"; 151].join(",");
        assert_eq!(field_of(request(&json!({"layout": many}), 0.0)), "layout");
        assert_eq!(
            field_of(request(&json!({"switch": "topre"}), 0.0)),
            "switch"
        );
        assert_eq!(field_of(request(&json!({"margin": -1}), 0.0)), "margin");
        assert_eq!(
            field_of(request(&json!({"plate_thickness": 0.4}), 0.0)),
            "plate_thickness"
        );
        assert_eq!(
            field_of(request(&json!({"mount_holes": "5"}), 0.0)),
            "mount_holes"
        );
        // Holes larger than the margin can hold run into the switches.
        assert_eq!(
            field_of(request(
                &json!({"margin": 1, "mount_hole_inset": 3, "mount_hole_diameter": 5}),
                0.0
            )),
            "mount_hole_inset"
        );
        assert_eq!(
            field_of(request(&json!({"layout": "1", "corner_radius": 20}), 0.0)),
            "corner_radius"
        );
        assert_eq!(field_of(request(&json!([1, 2]), 0.0)), "params");
        assert_eq!(
            field_of(request(
                &json!({"layout": "1", "margin": 0, "mount_holes": "none", "corner_radius": 9}),
                0.0
            )),
            "margin"
        );
    }

    #[test]
    fn thickness_notes() {
        let r = request(&json!({"plate_thickness": 3}), 0.0).unwrap();
        assert!(r.notes.iter().any(|n| n.contains("1.5 mm")));
        let r = request(&json!({}), 0.0).unwrap();
        assert!(r.notes.is_empty());
    }

    #[test]
    fn reply_reports_counts_and_positions() {
        let r = request(&json!({"layout": SIXTY}), 0.0).unwrap();
        let v = reply(&r, "Switch plate");
        assert_eq!(v["key_count"], 61);
        assert_eq!(v["stabilizer_count"], 5);
        assert_eq!(v["stabilizers"][4]["spacing_mm"], 100.0);
        assert_eq!(v["mount_holes"], 4);
    }
}
