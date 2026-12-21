use serde_json::{Value, json};

use crate::common::{PlanError, Step, box_op, field, integer, number, object, round};
use crate::plate::{Cut, Fields, Plate};
use crate::switch::{Family, Switch, read_switch, switch_cutout};

pub const BODY: &str = "Switch tester";
/// Width of each end foot (mm).
const FOOT: f64 = 8.0;
/// Plate border in front of and behind the switches (mm).
const BORDER: f64 = 4.0;
/// Gap between a foot and the first switch cell (mm).
const GAP: f64 = 2.0;
const FIELDS: Fields = Fields {
    edge: "count",
    overlap: "count",
    hole: "count",
    radius: "count",
};

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub count: u32,
    pub switch: Switch,
    /// Height of the plate's top above the table.
    pub height: f64,
    pub plate: Plate,
}

fn auto_height(family: Family) -> f64 {
    match family {
        Family::Mx => 14.0,
        Family::Choc => 10.0,
    }
}

pub fn request(params: &Value, origin_x: f64) -> Result<Request, PlanError> {
    object(params)?;
    let count = integer(params, "count", 4, (1, 8))?;
    let switch = read_switch(params)?;
    let family = switch.family;
    let raw = number(params, "stand_height", 0.0, (0.0, 40.0))?;
    let thickness = family.plate_thickness();
    let min = round(family.depth_below_plate() + thickness + 1.0);
    let height = if raw == 0.0 {
        auto_height(family)
    } else if raw < min {
        return Err(field(
            "stand_height",
            format!("must be 0 (auto) or at least {min} mm so the switch pins clear the table"),
        ));
    } else {
        raw
    };
    let pitch = family.pitch();
    let size = [
        round(2.0 * (FOOT + GAP) + pitch[0] * f64::from(count)),
        round(2.0 * BORDER + pitch[1]),
    ];
    let corner = [origin_x, 0.0];
    let cuts = (0..count)
        .map(|i| {
            let c = [
                corner[0] + FOOT + GAP + pitch[0] * (f64::from(i) + 0.5),
                corner[1] + BORDER + pitch[1] / 2.0,
            ];
            Cut::Poly(switch_cutout(&switch, c))
        })
        .collect();
    let plate = Plate {
        corner,
        size,
        z: round(height - thickness),
        thickness,
        radius: 0.0,
        cuts,
    };
    plate.check(&FIELDS)?;
    Ok(Request {
        count,
        switch,
        height,
        plate,
    })
}

pub fn steps(r: &Request) -> Vec<Step> {
    let mut out = r.plate.steps(0, BODY, 0);
    let [l, w] = r.plate.size;
    let c = r.plate.corner;
    // The feet reach halfway into the plate so they join it through a volume, not a face.
    let foot_h = r.plate.z + r.plate.thickness / 2.0;
    for x in [c[0], c[0] + l - FOOT] {
        out.push(box_op(0, [x, c[1], 0.0], [FOOT, w, foot_h], "join"));
    }
    out
}

pub fn reply(r: &Request, body: &str) -> Value {
    json!({
        "body": body,
        "count": r.count,
        "switch": r.switch.family.id(),
        "size_mm": [r.plate.size[0], r.plate.size[1], r.height],
        "plate_thickness_mm": r.plate.thickness,
        "cutout_mm": round(r.switch.cutout_size()),
        "notes": [
            "Print upright on its two feet, as built; the plate bridges between them.",
            "Use it to try switches, or print it first to find the cut-out fit adjustment for your printer.",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field_of(r: Result<Request, PlanError>) -> &'static str {
        match r {
            Err(PlanError::Field { field, .. }) => field,
            Ok(_) => "ok",
        }
    }

    #[test]
    fn four_mx_switches_in_a_row() {
        let r = request(&json!({}), 0.0).unwrap();
        assert_eq!(
            r.plate.size,
            [round(20.0 + 4.0 * 19.05), round(8.0 + 19.05)]
        );
        assert_eq!(r.height, 14.0);
        assert_eq!(r.plate.z, 12.5);
        assert_eq!(r.plate.cuts.len(), 4);
        let s = steps(&r);
        let joins: Vec<&Step> = s.iter().filter(|x| x.command == "solid.box").collect();
        assert_eq!(joins.len(), 2);
        assert_eq!(joins[0].params["height"], 13.25);
        assert_eq!(
            joins[1].params["corner"][0],
            round(20.0 + 4.0 * 19.05 - 8.0)
        );
    }

    #[test]
    fn switch_centres_step_by_the_pitch() {
        let r = request(&json!({"count": 3, "switch": "choc"}), 5.0).unwrap();
        for (i, c) in r.plate.cuts.iter().enumerate() {
            if let Cut::Poly(p) = c {
                let cx = (p[0][0] + p[2][0]) / 2.0;
                assert!((cx - (5.0 + 10.0 + 18.0 * (i as f64 + 0.5))).abs() < 1e-9);
            }
        }
        assert_eq!(r.height, 10.0);
    }

    #[test]
    fn count_and_height_limits() {
        assert_eq!(field_of(request(&json!({"count": 1}), 0.0)), "ok");
        assert_eq!(field_of(request(&json!({"count": 8}), 0.0)), "ok");
        assert_eq!(field_of(request(&json!({"count": 0}), 0.0)), "count");
        assert_eq!(field_of(request(&json!({"count": 9}), 0.0)), "count");
        assert_eq!(field_of(request(&json!({"count": 2.5}), 0.0)), "count");
        assert_eq!(
            field_of(request(&json!({"stand_height": 8}), 0.0)),
            "stand_height"
        );
        assert_eq!(field_of(request(&json!({"stand_height": 11}), 0.0)), "ok");
        assert_eq!(
            field_of(request(
                &json!({"switch": "choc", "stand_height": 7.7}),
                0.0
            )),
            "ok"
        );
        assert_eq!(
            field_of(request(&json!({"cutout_adjust": "x"}), 0.0)),
            "cutout_adjust"
        );
    }

    #[test]
    fn reply_values() {
        let r = request(&json!({"count": 6, "cutout_adjust": 0.2}), 0.0).unwrap();
        let v = reply(&r, "T");
        assert_eq!(v["count"], 6);
        assert_eq!(v["cutout_mm"], 14.2);
        assert_eq!(v["size_mm"][2], 14.0);
    }
}
