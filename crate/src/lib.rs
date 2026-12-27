#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

mod common;
mod host;
mod layout;
mod macro_pad;
mod plate;
mod switch;
mod switch_plate;
mod switch_tester;

#[cfg(target_arch = "wasm32")]
mod component {
    wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

    use craft::plugin::types::{FieldFailure, PluginError};
    use exports::craft::plugin::entry::Guest;
    use serde_json::{Value, json};

    use crate::common::{self, PlanError, Step};
    use crate::host::commands;
    use crate::macro_pad;
    use crate::switch_plate;
    use crate::switch_tester;

    struct Plugin;

    impl Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            commands::start();
            run_entry(&entry, &params).map_err(|e| commands::name_field(&entry, e))
        }
    }

    fn run_entry(entry: &str, params: &str) -> Result<String, PluginError> {
        let params: Value =
            serde_json::from_str(params).map_err(|e| invalid("params", e.to_string()))?;
        let result = match entry {
            "switch-plate" => run_switch_plate(&params),
            "macro-pad" => run_macro_pad(&params),
            "switch-tester" => run_switch_tester(&params),
            other => Err(invalid("entry", format!("unknown entry: {other}"))),
        };
        if result.is_ok() {
            let _ = commands::run("view.fit", "{}");
        }
        result
    }

    fn origin() -> Result<f64, PluginError> {
        let measure = parse(&commands::run("inspect.measure", "{}")?)?;
        Ok(common::origin_x(&measure))
    }

    /// Runs `steps` in order. `names` holds each body slot's name: a step with `target` acts
    /// on that body, a step with `creates` replaces the slot with the body the host made.
    fn run_steps(steps: &[Step], names: &mut [String]) -> Result<(), PluginError> {
        let mut sketches: Vec<Value> = Vec::new();
        for step in steps {
            let mut call = step.params.clone();
            common::resolve_sketch_refs(&mut call, &sketches).map_err(from_plan)?;
            if let Some(target) = step.target.and_then(|i| names.get(i)) {
                call["targets"] = json!([target]);
            }
            let reply = commands::run(step.command, &call.to_string())?;
            if step.command == common::SKETCH_CREATE {
                let id = common::sketch_id(&parse(&reply)?)
                    .ok_or_else(|| invalid("reply", "sketch.create gave no sketch id"))?;
                sketches.push(id);
            }
            if let Some(slot) = step.creates.and_then(|i| names.get_mut(i)) {
                *slot = created(&reply, slot);
            }
        }
        Ok(())
    }

    fn run_switch_plate(params: &Value) -> Result<String, PluginError> {
        let r = switch_plate::request(params, origin()?).map_err(from_plan)?;
        let mut names = [switch_plate::BODY.to_string()];
        run_steps(&switch_plate::steps(&r), &mut names)?;
        Ok(switch_plate::reply(&r, &names[0]).to_string())
    }

    fn run_macro_pad(params: &Value) -> Result<String, PluginError> {
        let r = macro_pad::request(params, origin()?).map_err(from_plan)?;
        let mut names = [macro_pad::CASE.to_string(), macro_pad::PLATE.to_string()];
        run_steps(&macro_pad::steps(&r), &mut names)?;
        Ok(macro_pad::reply(&r, &names[0], &names[1]).to_string())
    }

    fn run_switch_tester(params: &Value) -> Result<String, PluginError> {
        let r = switch_tester::request(params, origin()?).map_err(from_plan)?;
        let mut names = [switch_tester::BODY.to_string()];
        run_steps(&switch_tester::steps(&r), &mut names)?;
        Ok(switch_tester::reply(&r, &names[0]).to_string())
    }

    fn created(reply: &str, fallback: &str) -> String {
        serde_json::from_str::<Value>(reply)
            .ok()
            .and_then(|v| {
                v.get("created_bodies")?
                    .get(0)?
                    .as_str()
                    .map(str::to_string)
            })
            .unwrap_or_else(|| fallback.to_string())
    }

    fn parse(text: &str) -> Result<Value, PluginError> {
        serde_json::from_str(text).map_err(|e| invalid("reply", e.to_string()))
    }

    fn from_plan(e: PlanError) -> PluginError {
        match e {
            PlanError::Field { field, reason } => invalid(field, reason),
        }
    }

    fn invalid(field: &str, reason: impl Into<String>) -> PluginError {
        PluginError::InvalidInput(FieldFailure {
            field: field.into(),
            reason: reason.into(),
        })
    }

    export!(Plugin);
}
