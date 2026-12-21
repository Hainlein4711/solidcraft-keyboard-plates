use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, box_op, choice, cylinder_op, extrude, field, number, object, rectangle, round,
    sketch_finish, sketch_xy,
};
use crate::plate::{Cut, Fields, Plate, mount_holes};
use crate::switch::{Switch, read_switch, switch_cutout};

pub const CASE: &str = "Macro pad case";
pub const PLATE: &str = "Macro pad plate";
pub const GRIDS: &[&str] = &["3x3", "4x4", "4x5", "5x5", "2x4"];
const USB: &[&str] = &["center", "left", "right", "none"];
const ARRANGEMENTS: &[&str] = &["side-by-side", "assembled"];
const SCREWS: &[&str] = &["m2", "m3"];
/// Gap between the plate and the case walls, per side (mm).
const CLEARANCE: f64 = 0.5;
/// USB-C opening: wide and tall enough for a common cable plug's overmould.
const USB_W: f64 = 13.0;
const USB_H: f64 = 7.0;
/// The opening's lower edge sits this far above the floor.
const USB_LIFT: f64 = 1.0;
const FIELDS: Fields = Fields {
    edge: "margin",
    overlap: "grid",
    hole: "margin",
    radius: "corner_radius",
};

#[derive(Debug, Clone, PartialEq)]
pub struct Screw {
    pub name: &'static str,
    pub clearance: f64,
    pub pilot: f64,
    pub standoff: f64,
}

fn screw(id: &str) -> Screw {
    match id {
        "m3" => Screw {
            name: "M3",
            clearance: 3.4,
            pilot: 2.5,
            standoff: 6.0,
        },
        _ => Screw {
            name: "M2",
            clearance: 2.4,
            pilot: 1.7,
            standoff: 5.0,
        },
    }
}

/// Columns and rows of a grid choice: `4x5` is 4 keys across and 5 rows, `2x4` is 2 rows of 4.
pub fn grid_size(grid: &str) -> (usize, usize) {
    match grid {
        "3x3" => (3, 3),
        "4x5" => (4, 5),
        "5x5" => (5, 5),
        "2x4" => (4, 2),
        _ => (4, 4),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub grid: String,
    pub cols: usize,
    pub rows: usize,
    pub switch: Switch,
    pub screw: Screw,
    pub wall: f64,
    pub floor: f64,
    pub cavity: f64,
    pub usb: String,
    pub assembled: bool,
    pub inset: f64,
    /// Outer size of the case: length, width, height.
    pub case: [f64; 3],
    pub case_corner: [f64; 2],
    pub radius: f64,
    pub plate: Plate,
}

pub fn request(params: &Value, origin_x: f64) -> Result<Request, PlanError> {
    object(params)?;
    let grid = choice(params, "grid", "4x4", GRIDS)?;
    let (cols, rows) = grid_size(&grid);
    let switch = read_switch(params)?;
    let family = switch.family;
    let screw = screw(&choice(params, "screw", "m2", SCREWS)?);
    let margin = number(params, "margin", 5.0, (4.0, 20.0))?;
    let radius = number(params, "corner_radius", 2.0, (0.0, 10.0))?;
    let wall = number(params, "wall", 2.4, (1.2, 6.0))?;
    let floor = number(params, "floor", 2.0, (1.2, 6.0))?;
    let cavity = number(params, "cavity_depth", 12.0, (4.0, 40.0))?;
    let usb = choice(params, "usb", "center", USB)?;
    let assembled = choice(params, "arrangement", "side-by-side", ARRANGEMENTS)? == "assembled";

    let need = family.depth_below_plate();
    if cavity < need {
        return Err(field(
            "cavity_depth",
            format!("must be at least {need} mm so the switches' pins clear the floor"),
        ));
    }
    if usb != "none" && cavity < USB_LIFT + USB_H + 0.5 {
        return Err(field(
            "cavity_depth",
            format!(
                "must be at least {} mm for the USB-C opening (or set USB-C opening to none)",
                USB_LIFT + USB_H + 0.5
            ),
        ));
    }

    let pitch = family.pitch();
    let thickness = family.plate_thickness();
    let size = [
        round(2.0 * margin + pitch[0] * cols as f64),
        round(2.0 * margin + pitch[1] * rows as f64),
    ];
    let inset = round((margin / 2.0 + 0.5).max(screw.clearance / 2.0 + 1.0));
    let case = [
        round(size[0] + 2.0 * (CLEARANCE + wall)),
        round(size[1] + 2.0 * (CLEARANCE + wall)),
        round(floor + cavity + thickness),
    ];
    let case_corner = [origin_x, 0.0];
    let (plate_corner, plate_z) = if assembled {
        (
            [origin_x + wall + CLEARANCE, wall + CLEARANCE],
            floor + cavity,
        )
    } else {
        ([origin_x + case[0] + 10.0, 0.0], 0.0)
    };
    let mut cuts = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let centre = [
                plate_corner[0] + margin + pitch[0] * (c as f64 + 0.5),
                plate_corner[1] + margin + pitch[1] * (r as f64 + 0.5),
            ];
            cuts.push(Cut::Poly(switch_cutout(&switch, centre)));
        }
    }
    for h in mount_holes(4, inset, size) {
        cuts.push(Cut::Hole {
            centre: [plate_corner[0] + h[0], plate_corner[1] + h[1]],
            diameter: screw.clearance,
        });
    }
    let plate = Plate {
        corner: plate_corner,
        size,
        z: plate_z,
        thickness,
        radius,
        cuts,
    };
    plate.check(&FIELDS)?;
    Ok(Request {
        grid,
        cols,
        rows,
        switch,
        screw,
        wall,
        floor,
        cavity,
        usb,
        assembled,
        inset,
        case,
        case_corner,
        radius,
        plate,
    })
}

/// Centre of the USB-C opening along X, or `None` without one.
pub fn usb_x(r: &Request) -> Option<f64> {
    let t = match r.usb.as_str() {
        "left" => 0.25,
        "right" => 0.75,
        "center" => 0.5,
        _ => return None,
    };
    Some(round(r.case_corner[0] + r.case[0] * t))
}

/// Standoff centres in the world: under the plate's mounting holes as it sits in the case.
pub fn standoffs(r: &Request) -> Vec<[f64; 2]> {
    let o = [
        r.case_corner[0] + r.wall + CLEARANCE,
        r.case_corner[1] + r.wall + CLEARANCE,
    ];
    mount_holes(4, r.inset, r.plate.size)
        .into_iter()
        .map(|h| [round(o[0] + h[0]), round(o[1] + h[1])])
        .collect()
}

pub fn steps(r: &Request) -> Vec<Step> {
    let [l, w, h] = r.case;
    let c0 = r.case_corner;
    let outer_r = if r.radius > 0.0 {
        r.radius + CLEARANCE + r.wall
    } else {
        0.0
    };
    let inner_r = if r.radius > 0.0 {
        r.radius + CLEARANCE
    } else {
        0.0
    };
    let mut out = vec![
        sketch_xy(0.0),
        rectangle(c0, [c0[0] + l, c0[1] + w], outer_r),
        sketch_finish(),
        extrude(0, h, "new", 0, Some(CASE)),
        sketch_xy(r.floor),
        rectangle(
            [c0[0] + r.wall, c0[1] + r.wall],
            [c0[0] + l - r.wall, c0[1] + w - r.wall],
            inner_r,
        ),
        sketch_finish(),
        extrude(1, h - r.floor + 1.0, "cut", 0, None),
    ];
    let up = [0.0, 0.0, 1.0];
    let depth = (r.cavity - 1.0).min(8.0);
    for s in standoffs(r) {
        out.push(cylinder_op(
            0,
            [s[0], s[1], r.floor - 0.5],
            r.screw.standoff,
            r.cavity + 0.5,
            up,
            "join",
        ));
        out.push(cylinder_op(
            0,
            [s[0], s[1], r.floor + r.cavity - depth],
            r.screw.pilot,
            depth + 0.5,
            up,
            "cut",
        ));
    }
    if let Some(x) = usb_x(r) {
        let z = r.floor + USB_LIFT + USB_H / 2.0;
        let y0 = c0[1] + w - r.wall - 1.0;
        let straight = USB_W - USB_H;
        out.push(box_op(
            0,
            [x - straight / 2.0, y0, z - USB_H / 2.0],
            [straight, r.wall + 2.0, USB_H],
            "cut",
        ));
        for dx in [-straight / 2.0, straight / 2.0] {
            out.push(cylinder_op(
                0,
                [x + dx, y0, z],
                USB_H,
                r.wall + 2.0,
                [0.0, 1.0, 0.0],
                "cut",
            ));
        }
    }
    out.extend(r.plate.steps(1, PLATE, 2));
    out
}

pub fn reply(r: &Request, case: &str, plate: &str) -> Value {
    let mut notes = vec![
        format!(
            "Print the case floor-down and the plate flat. Fasten the plate with four {} screws about 6 mm long into the standoffs.",
            r.screw.name
        ),
        format!(
            "{} mm of room under the plate for wiring, a PCB or a controller board.",
            r.cavity
        ),
    ];
    if r.usb != "none" {
        notes.push(
            "The USB-C opening is in the back wall (the side away from the bottom row).".into(),
        );
    }
    json!({
        "case_body": case,
        "plate_body": plate,
        "grid": r.grid,
        "key_count": r.cols * r.rows,
        "switch": r.switch.family.id(),
        "case_size_mm": r.case,
        "plate_size_mm": r.plate.size,
        "plate_thickness_mm": r.plate.thickness,
        "standoffs": 4,
        "screw": r.screw.name,
        "usb": r.usb,
        "arrangement": if r.assembled { "assembled" } else { "side-by-side" },
        "notes": notes,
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
    fn grids() {
        assert_eq!(grid_size("3x3"), (3, 3));
        assert_eq!(grid_size("4x4"), (4, 4));
        assert_eq!(grid_size("4x5"), (4, 5));
        assert_eq!(grid_size("5x5"), (5, 5));
        assert_eq!(grid_size("2x4"), (4, 2));
        for g in GRIDS {
            let r = request(&json!({"grid": g}), 0.0).unwrap();
            assert_eq!(r.plate.cuts.len(), r.cols * r.rows + 4, "{g}");
        }
    }

    #[test]
    fn default_four_by_four() {
        let r = request(&json!({}), 0.0).unwrap();
        let plate = round(10.0 + 4.0 * 19.05);
        assert_eq!(r.plate.size, [plate, plate]);
        assert_eq!(r.case, [round(plate + 5.8), round(plate + 5.8), 15.5]);
        // Side by side: the plate starts 10 mm right of the case, flat on Z = 0.
        assert_eq!(r.plate.corner, [round(plate + 5.8 + 10.0), 0.0]);
        assert_eq!(r.plate.z, 0.0);
        assert_eq!(r.inset, 3.0);
        let s = steps(&r);
        // case 8 + standoffs 8 + USB 3 + plate 4 + cut sketch 1 + 20 cuts + 2
        assert_eq!(s.len(), 8 + 8 + 3 + 4 + 1 + 20 + 2);
        assert_eq!(s.iter().filter(|x| x.creates.is_some()).count(), 2);
    }

    #[test]
    fn standoffs_sit_under_the_plate_holes_when_assembled() {
        let r = request(&json!({"arrangement": "assembled", "screw": "m3"}), 20.0).unwrap();
        assert_eq!(r.plate.z, 14.0);
        let holes: Vec<[f64; 2]> = r
            .plate
            .cuts
            .iter()
            .filter_map(|c| match c {
                Cut::Hole { centre, diameter } => {
                    assert_eq!(*diameter, 3.4);
                    Some(centre.map(round))
                }
                _ => None,
            })
            .collect();
        assert_eq!(holes, standoffs(&r));
    }

    #[test]
    fn usb_positions() {
        let x = |usb: &str| usb_x(&request(&json!({"usb": usb}), 0.0).unwrap());
        let r = request(&json!({}), 0.0).unwrap();
        assert_eq!(x("center"), Some(round(r.case[0] / 2.0)));
        assert_eq!(x("left"), Some(round(r.case[0] / 4.0)));
        assert_eq!(x("right"), Some(round(r.case[0] * 0.75)));
        assert_eq!(x("none"), None);
        let s = steps(&request(&json!({"usb": "none"}), 0.0).unwrap());
        assert!(!s.iter().any(|x| x.command == "solid.box"));
    }

    #[test]
    fn choc_pitch_and_depth() {
        let r = request(
            &json!({"switch": "choc", "grid": "3x3", "cavity_depth": 9}),
            0.0,
        )
        .unwrap();
        assert_eq!(r.plate.size, [10.0 + 54.0, 10.0 + 51.0]);
        assert_eq!(r.plate.thickness, 1.2);
        assert_eq!(
            field_of(request(
                &json!({"switch": "choc", "usb": "none", "cavity_depth": 5}),
                0.0
            )),
            "cavity_depth"
        );
        assert_eq!(
            field_of(request(
                &json!({"switch": "choc", "usb": "none", "cavity_depth": 5.5}),
                0.0
            )),
            "ok"
        );
    }

    #[test]
    fn bad_values() {
        assert_eq!(field_of(request(&json!({"grid": "9x9"}), 0.0)), "grid");
        assert_eq!(
            field_of(request(&json!({"cavity_depth": 6}), 0.0)),
            "cavity_depth"
        );
        assert_eq!(
            field_of(request(&json!({"cavity_depth": 8}), 0.0)),
            "cavity_depth"
        );
        assert_eq!(field_of(request(&json!({"cavity_depth": 8.5}), 0.0)), "ok");
        assert_eq!(field_of(request(&json!({"wall": 0.5}), 0.0)), "wall");
        assert_eq!(field_of(request(&json!({"usb": "top"}), 0.0)), "usb");
        assert_eq!(
            field_of(request(
                &json!({"switch": "choc", "cutout_style": "notched"}),
                0.0
            )),
            "cutout_style"
        );
        assert_eq!(field_of(request(&json!("x"), 0.0)), "params");
    }

    #[test]
    fn reply_names_both_bodies() {
        let r = request(&json!({"grid": "2x4"}), 0.0).unwrap();
        let v = reply(&r, "A", "B");
        assert_eq!(v["key_count"], 8);
        assert_eq!(v["case_body"], "A");
        assert_eq!(v["plate_body"], "B");
    }
}
