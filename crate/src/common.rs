use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    Field { field: &'static str, reason: String },
}

pub fn field(field: &'static str, reason: impl Into<String>) -> PlanError {
    PlanError::Field {
        field,
        reason: reason.into(),
    }
}

/// Rounds to 1e-9 mm so the host receives tidy numbers (and never `-0`).
pub fn round(v: f64) -> f64 {
    let r = (v * 1e9).round() / 1e9;
    if r == 0.0 { 0.0 } else { r }
}

pub fn object(params: &Value) -> Result<(), PlanError> {
    if params.is_object() {
        Ok(())
    } else {
        Err(field("params", "must be an object"))
    }
}

pub fn number(
    params: &Value,
    key: &'static str,
    default: f64,
    range: (f64, f64),
) -> Result<f64, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => {
            let n = v.as_f64().ok_or_else(|| field(key, "must be a number"))?;
            if n.is_finite() && n >= range.0 && n <= range.1 {
                Ok(n)
            } else {
                Err(field(
                    key,
                    format!("must be between {} and {}", range.0, range.1),
                ))
            }
        }
    }
}

pub fn integer(
    params: &Value,
    key: &'static str,
    default: u32,
    range: (u32, u32),
) -> Result<u32, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => {
            let n = v
                .as_f64()
                .ok_or_else(|| field(key, "must be a whole number"))?;
            let ok = n.is_finite()
                && n.fract() == 0.0
                && n >= f64::from(range.0)
                && n <= f64::from(range.1);
            if !ok {
                return Err(field(
                    key,
                    format!("must be a whole number from {} to {}", range.0, range.1),
                ));
            }
            // In range and whole, so the conversion is exact.
            Ok(range.0 + (n - f64::from(range.0)) as u32)
        }
    }
}

pub fn boolean(params: &Value, key: &'static str, default: bool) -> Result<bool, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_bool()
            .ok_or_else(|| field(key, "must be true or false")),
    }
}

pub fn choice(
    params: &Value,
    key: &'static str,
    default: &str,
    allowed: &[&str],
) -> Result<String, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default.to_string()),
        Some(v) => {
            let s = v.as_str().ok_or_else(|| field(key, "must be a string"))?;
            if allowed.contains(&s) {
                Ok(s.to_string())
            } else {
                Err(field(
                    key,
                    format!("must be one of: {}", allowed.join(", ")),
                ))
            }
        }
    }
}

pub fn max_x(measure: &Value) -> Option<f64> {
    measure
        .get("bodies")?
        .as_array()?
        .iter()
        .filter_map(|b| b.get("bbox")?.get("max")?.get(0)?.as_f64())
        .reduce(f64::max)
}

/// Where a new part starts on X: 10 mm right of everything already in the design.
pub fn origin_x(measure: &Value) -> f64 {
    round(max_x(measure).map(|x| x + 10.0).unwrap_or(0.0))
}

/// One host command call. `target` names the body slot the call acts on (the runner adds
/// `targets`); `creates` names the slot whose body name the reply's created body replaces.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub command: &'static str,
    pub params: Value,
    pub target: Option<usize>,
    pub creates: Option<usize>,
}

impl Step {
    fn plain(command: &'static str, params: Value) -> Step {
        Step {
            command,
            params,
            target: None,
            creates: None,
        }
    }
}

/// The command whose reply gives the id later steps refer to with [`sketch_ref`].
pub const SKETCH_CREATE: &str = "sketch.create";

const SKETCH_REF: &str = "$sketch";

/// A placeholder for the id of the `index`-th sketch this entry creates (counted from 0).
pub fn sketch_ref(index: usize) -> Value {
    json!({ SKETCH_REF: index })
}

/// The sketch id in a `sketch.create` reply.
pub fn sketch_id(reply: &Value) -> Option<Value> {
    match reply.get("sketch")? {
        id @ (Value::Number(_) | Value::String(_)) => Some(id.clone()),
        _ => None,
    }
}

/// Replaces every [`sketch_ref`] placeholder in `params` with the id of that sketch.
pub fn resolve_sketch_refs(params: &mut Value, sketches: &[Value]) -> Result<(), PlanError> {
    let wanted = params
        .as_object()
        .filter(|o| o.len() == 1)
        .and_then(|o| o.get(SKETCH_REF))
        .map(|v| v.as_u64().and_then(|i| usize::try_from(i).ok()));
    match wanted {
        Some(index) => {
            let id = index
                .and_then(|i| sketches.get(i))
                .ok_or_else(|| field("sketch", "refers to a sketch this entry has not made"))?;
            *params = id.clone();
            Ok(())
        }
        None => match params {
            Value::Array(items) => items
                .iter_mut()
                .try_for_each(|v| resolve_sketch_refs(v, sketches)),
            Value::Object(map) => map
                .values_mut()
                .try_for_each(|v| resolve_sketch_refs(v, sketches)),
            _ => Ok(()),
        },
    }
}

fn pt(p: [f64; 2]) -> Value {
    json!([round(p[0]), round(p[1])])
}

/// A sketch on the XY plane lifted to height `z`.
pub fn sketch_xy(z: f64) -> Step {
    Step::plain(SKETCH_CREATE, json!({"plane": "XY", "offset": round(z)}))
}

pub fn sketch_finish() -> Step {
    Step::plain("sketch.finish", json!({}))
}

/// A closed polyline through `points` in the open sketch.
pub fn polygon(points: &[[f64; 2]]) -> Step {
    let pts: Vec<Value> = points.iter().map(|p| pt(*p)).collect();
    Step::plain("sketch.line", json!({"points": pts, "closed": true}))
}

/// A rectangle from `p0` to `p1` in the open sketch, with rounded corners when `radius > 0`.
pub fn rectangle(p0: [f64; 2], p1: [f64; 2], radius: f64) -> Step {
    if radius > 0.0 {
        Step::plain(
            "sketch.rectangle.rounded",
            json!({"p0": pt(p0), "p1": pt(p1), "radius": round(radius)}),
        )
    } else {
        Step::plain(
            "sketch.rectangle.two_point",
            json!({"p0": pt(p0), "p1": pt(p1)}),
        )
    }
}

pub fn circle(centre: [f64; 2], diameter: f64) -> Step {
    Step::plain(
        "sketch.circle.center",
        json!({"center": pt(centre), "diameter": round(diameter)}),
    )
}

/// Extrudes sketch number `sketch` upwards. `name` is given: a new body in `slot`;
/// otherwise `op` (`cut` or `join`) acts on the body in `slot`.
pub fn extrude(sketch: usize, distance: f64, op: &str, slot: usize, name: Option<&str>) -> Step {
    let mut params = json!({
        "sketch": sketch_ref(sketch),
        "distance": round(distance),
        "direction": "positive",
        "operation": op,
    });
    match name {
        Some(n) => {
            params["body_name"] = json!(n);
            Step {
                command: "solid.extrude",
                params,
                target: None,
                creates: Some(slot),
            }
        }
        None => Step {
            command: "solid.extrude",
            params,
            target: Some(slot),
            creates: None,
        },
    }
}

/// A box joined to or cut from the body in `slot`.
pub fn box_op(slot: usize, corner: [f64; 3], size: [f64; 3], op: &str) -> Step {
    Step {
        command: "solid.box",
        params: json!({
            "length": round(size[0]),
            "width": round(size[1]),
            "height": round(size[2]),
            "corner": corner.map(round),
            "operation": op,
        }),
        target: Some(slot),
        creates: None,
    }
}

/// A cylinder along `axis` from `base`, joined to or cut from the body in `slot`.
pub fn cylinder_op(
    slot: usize,
    base: [f64; 3],
    diameter: f64,
    height: f64,
    axis: [f64; 3],
    op: &str,
) -> Step {
    Step {
        command: "solid.cylinder",
        params: json!({
            "base": base.map(round),
            "diameter": round(diameter),
            "height": round(height),
            "axis": axis,
            "operation": op,
        }),
        target: Some(slot),
        creates: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sketch_refs_are_replaced_with_created_ids() {
        let mut params = json!({"sketch": sketch_ref(1), "distance": 5.0});
        resolve_sketch_refs(&mut params, &[json!(4), json!(7)]).unwrap();
        assert_eq!(params, json!({"sketch": 7, "distance": 5.0}));
    }

    #[test]
    fn a_ref_to_a_sketch_not_yet_made_is_an_error() {
        let mut params = json!({"sketch": sketch_ref(2)});
        let err = resolve_sketch_refs(&mut params, &[json!(1)]).unwrap_err();
        assert!(matches!(
            err,
            PlanError::Field {
                field: "sketch",
                ..
            }
        ));
    }

    #[test]
    fn sketch_id_is_read_from_the_reply() {
        assert_eq!(sketch_id(&json!({"sketch": 3})), Some(json!(3)));
        assert_eq!(
            sketch_id(&json!({"sketch": "Sketch2"})),
            Some(json!("Sketch2"))
        );
        assert_eq!(sketch_id(&json!({"name": "Sketch2"})), None);
        assert_eq!(sketch_id(&json!({"sketch": null})), None);
    }

    #[test]
    fn numbers_are_checked_for_type_and_range() {
        let p = json!({"a": 2.0, "b": "x", "c": 99.0, "d": null});
        assert_eq!(number(&p, "a", 1.0, (0.0, 5.0)), Ok(2.0));
        assert!(number(&p, "b", 1.0, (0.0, 5.0)).is_err());
        assert!(number(&p, "c", 1.0, (0.0, 5.0)).is_err());
        assert_eq!(number(&p, "d", 1.0, (0.0, 5.0)), Ok(1.0));
        assert_eq!(number(&p, "missing", 1.5, (0.0, 5.0)), Ok(1.5));
    }

    #[test]
    fn integers_must_be_whole_and_in_range() {
        let p = json!({"a": 3, "b": 2.5, "c": 9, "d": -1, "e": "4", "f": 1e300});
        assert_eq!(integer(&p, "a", 1, (1, 8)), Ok(3));
        assert!(integer(&p, "b", 1, (1, 8)).is_err());
        assert!(integer(&p, "c", 1, (1, 8)).is_err());
        assert!(integer(&p, "d", 1, (1, 8)).is_err());
        assert!(integer(&p, "e", 1, (1, 8)).is_err());
        assert!(integer(&p, "f", 1, (1, 8)).is_err());
        assert_eq!(integer(&p, "missing", 4, (1, 8)), Ok(4));
    }

    #[test]
    fn booleans_choices_and_objects() {
        let p = json!({"t": true, "n": 1, "s": "mx", "bad": "x", "num": 3});
        assert_eq!(boolean(&p, "t", false), Ok(true));
        assert!(boolean(&p, "n", false).is_err());
        assert_eq!(choice(&p, "s", "choc", &["mx", "choc"]), Ok("mx".into()));
        assert!(choice(&p, "bad", "mx", &["mx", "choc"]).is_err());
        assert!(choice(&p, "num", "mx", &["mx", "choc"]).is_err());
        assert!(object(&json!([1])).is_err());
        assert!(object(&p).is_ok());
    }

    #[test]
    fn origin_sits_right_of_existing_bodies() {
        let m = json!({"bodies": [{"bbox": {"max": [40.0, 1.0, 1.0]}}, {"bbox": {"max": [12.0, 0.0, 0.0]}}]});
        assert_eq!(origin_x(&m), 50.0);
        assert_eq!(origin_x(&json!({})), 0.0);
    }

    #[test]
    fn rectangles_use_the_rounded_command_only_with_a_radius() {
        assert_eq!(
            rectangle([0.0, 0.0], [5.0, 5.0], 0.0).command,
            "sketch.rectangle.two_point"
        );
        assert_eq!(
            rectangle([0.0, 0.0], [5.0, 5.0], 1.0).command,
            "sketch.rectangle.rounded"
        );
    }
}
