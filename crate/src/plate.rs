//! A flat plate with cut-outs: its outline is extruded from one sketch, and every cut-out is
//! cut through it from a second sketch in a single extrude.

use crate::common::{
    PlanError, Step, circle, extrude, field, polygon, rectangle, round, sketch_finish, sketch_xy,
};

/// Smallest web left between two cut-outs, or between a cut-out and the plate edge (mm).
pub const MIN_WEB: f64 = 0.2;
/// Smallest web left around a mounting hole (mm).
pub const HOLE_WEB: f64 = 0.8;

#[derive(Debug, Clone, PartialEq)]
pub enum Cut {
    Poly(Vec<[f64; 2]>),
    Hole { centre: [f64; 2], diameter: f64 },
}

impl Cut {
    fn bbox(&self) -> [f64; 4] {
        match self {
            Cut::Poly(p) => p
                .iter()
                .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, q| {
                    [
                        b[0].min(q[0]),
                        b[1].min(q[1]),
                        b[2].max(q[0]),
                        b[3].max(q[1]),
                    ]
                }),
            Cut::Hole {
                centre: c,
                diameter: d,
            } => {
                let r = d / 2.0;
                [c[0] - r, c[1] - r, c[0] + r, c[1] + r]
            }
        }
    }

    fn is_hole(&self) -> bool {
        matches!(self, Cut::Hole { .. })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Plate {
    /// Lower-left corner in the world (mm).
    pub corner: [f64; 2],
    pub size: [f64; 2],
    /// Height of the plate's underside.
    pub z: f64,
    pub thickness: f64,
    pub radius: f64,
    pub cuts: Vec<Cut>,
}

/// Which entry field a failed check names.
pub struct Fields {
    pub edge: &'static str,
    pub overlap: &'static str,
    pub hole: &'static str,
    pub radius: &'static str,
}

impl Plate {
    /// Signed distance from `p` to the rounded outline, positive inside.
    fn inside(&self, p: [f64; 2]) -> f64 {
        let r = self.radius;
        let c = [
            self.corner[0] + self.size[0] / 2.0,
            self.corner[1] + self.size[1] / 2.0,
        ];
        let qx = (p[0] - c[0]).abs() - (self.size[0] / 2.0 - r);
        let qy = (p[1] - c[1]).abs() - (self.size[1] / 2.0 - r);
        let outside = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
        -outside
    }

    /// Every cut-out lies inside the outline and no two touch.
    pub fn check(&self, f: &Fields) -> Result<(), PlanError> {
        let short = self.size[0].min(self.size[1]);
        if self.radius > 0.0 && self.radius >= short / 2.0 - 0.01 {
            return Err(field(
                f.radius,
                format!(
                    "must be less than half the plate's shorter side ({} mm)",
                    round(short / 2.0)
                ),
            ));
        }
        let boxes: Vec<[f64; 4]> = self.cuts.iter().map(Cut::bbox).collect();
        for (cut, b) in self.cuts.iter().zip(&boxes) {
            let fits = match cut {
                Cut::Poly(_) => [[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]]
                    .iter()
                    .all(|q| self.inside(*q) >= MIN_WEB),
                Cut::Hole { centre, diameter } => self.inside(*centre) >= diameter / 2.0 + HOLE_WEB,
            };
            if !fits {
                let at = [round(b[0] - self.corner[0]), round(b[1] - self.corner[1])];
                return Err(if cut.is_hole() {
                    field(
                        f.hole,
                        format!(
                            "a mounting hole at {at:?} mm breaks through the plate edge; raise the inset"
                        ),
                    )
                } else {
                    field(
                        f.edge,
                        format!(
                            "a cut-out at {at:?} mm reaches the plate edge; raise the margin or lower the corner radius"
                        ),
                    )
                });
            }
        }
        for i in 0..boxes.len() {
            for j in (i + 1)..boxes.len() {
                let (a, b) = (boxes[i], boxes[j]);
                let holes = self.cuts[i].is_hole() || self.cuts[j].is_hole();
                let gap = if holes { HOLE_WEB } else { MIN_WEB };
                let apart = a[2] + gap <= b[0]
                    || b[2] + gap <= a[0]
                    || a[3] + gap <= b[1]
                    || b[3] + gap <= a[1];
                if !apart {
                    let at = [round(a[0] - self.corner[0]), round(a[1] - self.corner[1])];
                    return Err(if holes {
                        field(
                            f.hole,
                            format!(
                                "a mounting hole runs into a cut-out near {at:?} mm; raise the margin or change the inset"
                            ),
                        )
                    } else {
                        field(f.overlap, format!("two cut-outs overlap near {at:?} mm"))
                    });
                }
            }
        }
        Ok(())
    }

    /// The host calls that build the plate as a new body in `slot`. The plate uses sketches
    /// `first_sketch` and `first_sketch + 1`.
    pub fn steps(&self, slot: usize, name: &str, first_sketch: usize) -> Vec<Step> {
        let p0 = self.corner;
        let p1 = [p0[0] + self.size[0], p0[1] + self.size[1]];
        let mut out = vec![
            sketch_xy(self.z),
            rectangle(p0, p1, self.radius),
            sketch_finish(),
            extrude(first_sketch, self.thickness, "new", slot, Some(name)),
        ];
        if self.cuts.is_empty() {
            return out;
        }
        out.push(sketch_xy(self.z - 1.0));
        for cut in &self.cuts {
            out.push(match cut {
                Cut::Poly(p) => polygon(p),
                Cut::Hole { centre, diameter } => circle(*centre, *diameter),
            });
        }
        out.push(sketch_finish());
        out.push(extrude(
            first_sketch + 1,
            self.thickness + 2.0,
            "cut",
            slot,
            None,
        ));
        out
    }
}

/// Mounting-hole centres for `count` holes `inset` mm in from the edges of a plate of `size`,
/// measured from its lower-left corner: 4 at the corners, 6 adds the middle of the top and
/// bottom edges, 8 puts two on each of those edges at the thirds.
pub fn mount_holes(count: u32, inset: f64, size: [f64; 2]) -> Vec<[f64; 2]> {
    let (w, h) = (size[0], size[1]);
    let mut out = match count {
        0 => return Vec::new(),
        _ => vec![
            [inset, inset],
            [w - inset, inset],
            [w - inset, h - inset],
            [inset, h - inset],
        ],
    };
    let along: &[f64] = match count {
        6 => &[0.5],
        8 => &[1.0 / 3.0, 2.0 / 3.0],
        _ => &[],
    };
    for t in along {
        out.push([w * t, inset]);
        out.push([w * t, h - inset]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: Fields = Fields {
        edge: "margin",
        overlap: "layout",
        hole: "mount_holes",
        radius: "corner_radius",
    };

    fn square(c: [f64; 2], h: f64) -> Cut {
        Cut::Poly(vec![
            [c[0] - h, c[1] - h],
            [c[0] + h, c[1] - h],
            [c[0] + h, c[1] + h],
            [c[0] - h, c[1] + h],
        ])
    }

    fn plate(cuts: Vec<Cut>, radius: f64) -> Plate {
        Plate {
            corner: [100.0, 0.0],
            size: [40.0, 30.0],
            z: 0.0,
            thickness: 1.5,
            radius,
            cuts,
        }
    }

    fn err_field(p: &Plate) -> &'static str {
        match p.check(&F) {
            Err(PlanError::Field { field, .. }) => field,
            Ok(()) => "ok",
        }
    }

    #[test]
    fn inside_distance_follows_the_rounded_outline() {
        let p = plate(vec![], 5.0);
        assert!((p.inside([120.0, 15.0]) - 15.0).abs() < 1e-9);
        assert!((p.inside([101.0, 15.0]) - 1.0).abs() < 1e-9);
        assert!(
            p.inside([100.5, 0.5]) < 0.0,
            "the rounded corner is cut away"
        );
        assert!(p.inside([99.0, 15.0]) < 0.0);
    }

    #[test]
    fn good_cuts_pass() {
        let p = plate(
            vec![square([110.0, 15.0], 7.0), square([129.05, 15.0], 7.0)],
            2.0,
        );
        assert_eq!(err_field(&p), "ok");
    }

    #[test]
    fn overlapping_cutouts_fail() {
        let p = plate(
            vec![square([110.0, 15.0], 7.0), square([123.0, 15.0], 7.0)],
            0.0,
        );
        assert_eq!(err_field(&p), "layout");
    }

    #[test]
    fn cutouts_at_the_edge_fail() {
        assert_eq!(
            err_field(&plate(vec![square([107.1, 15.0], 7.0)], 0.0)),
            "margin"
        );
        // Clear of a square corner, but not of a 6 mm rounded one.
        let c = square([108.0, 8.0], 7.0);
        assert_eq!(err_field(&plate(vec![c.clone()], 0.0)), "ok");
        assert_eq!(err_field(&plate(vec![c], 6.0)), "margin");
    }

    #[test]
    fn holes_need_a_web_to_the_edge_and_the_cutouts() {
        let hole = |x: f64, y: f64| Cut::Hole {
            centre: [x, y],
            diameter: 2.4,
        };
        assert_eq!(err_field(&plate(vec![hole(103.0, 3.0)], 0.0)), "ok");
        assert_eq!(
            err_field(&plate(vec![hole(101.5, 3.0)], 0.0)),
            "mount_holes"
        );
        assert_eq!(
            err_field(&plate(
                vec![hole(103.0, 3.0), square([110.0, 11.0], 7.0)],
                0.0
            )),
            "mount_holes"
        );
    }

    #[test]
    fn radius_must_fit_the_plate() {
        assert_eq!(err_field(&plate(vec![], 15.0)), "corner_radius");
        assert_eq!(err_field(&plate(vec![], 14.0)), "ok");
    }

    #[test]
    fn steps_build_then_cut_in_one_go() {
        let p = plate(
            vec![
                square([110.0, 15.0], 7.0),
                Cut::Hole {
                    centre: [103.0, 3.0],
                    diameter: 2.4,
                },
            ],
            2.0,
        );
        let s = p.steps(1, "Plate", 2);
        let commands: Vec<&str> = s.iter().map(|x| x.command).collect();
        assert_eq!(
            commands,
            [
                "sketch.create",
                "sketch.rectangle.rounded",
                "sketch.finish",
                "solid.extrude",
                "sketch.create",
                "sketch.line",
                "sketch.circle.center",
                "sketch.finish",
                "solid.extrude"
            ]
        );
        assert_eq!(s[3].creates, Some(1));
        assert_eq!(s[3].params["body_name"], "Plate");
        assert_eq!(s[3].params["sketch"], crate::common::sketch_ref(2));
        assert_eq!(s[8].target, Some(1));
        assert_eq!(s[8].params["operation"], "cut");
        assert_eq!(s[8].params["distance"], 3.5);
        assert_eq!(s[4].params["offset"], -1.0);
        assert_eq!(s[8].params["sketch"], crate::common::sketch_ref(3));
        assert_eq!(plate(vec![], 0.0).steps(0, "P", 0).len(), 4);
    }

    #[test]
    fn hole_patterns() {
        let s = [100.0, 60.0];
        assert!(mount_holes(0, 3.0, s).is_empty());
        assert_eq!(
            mount_holes(4, 3.0, s),
            vec![[3.0, 3.0], [97.0, 3.0], [97.0, 57.0], [3.0, 57.0]]
        );
        let six = mount_holes(6, 3.0, s);
        assert_eq!(six.len(), 6);
        assert!(six.contains(&[50.0, 3.0]) && six.contains(&[50.0, 57.0]));
        assert_eq!(mount_holes(8, 3.0, s).len(), 8);
    }
}
