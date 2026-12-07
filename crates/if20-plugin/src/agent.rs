//! AI agents operating the IF-20 desktop application through MCP, on plugin-kit's agent
//! transport (`plugin-kit-agent`, K-AGENT: adapted from the CA-72's own agents, which it keeps
//! until it moves onto the kit; Malleator takes the kit's unchanged).
//!
//! - **Who listens.** The desktop application only, and only once the player allows agents
//!   (SETTINGS > AGENTS: ALLOW, kept in `settings.toml` as `[agents] allow = true`; off by
//!   default). A plug-in in a host never listens. There is no network listener: a private local
//!   socket (0700 folder, 0600 socket on Unix; AF_UNIX in the user's temporary folder on
//!   Windows) in [`dir`] (`IF20_AGENT_DIR` names another).
//! - **Who answers.** The editor's window thread, a bounded number of requests a frame
//!   ([`PER_FRAME`]), through the host's parameters as the mouse would. Never the audio thread:
//!   when no agent is connected nothing runs at all, and the audio thread sees only parameters
//!   move.
//! - **The bridge.** `if20-mcp` (`src/bin/mcp.rs`), the program an MCP client starts: it speaks
//!   MCP on its standard input and output and forwards each tool to the open application.
//!
//! The tools: [`config`]. Every instance tool is answered by [`dispatch`], which knows nothing
//! of windows, so the tests drive it with a stand-in [`Host`].

use crate::macros::{MACROS, MACRO_IDS};
use crate::params::Ms20Params;
use nih_plug::params::Params;
use plugin_kit_agent::tools::{Runs, Tool};
use plugin_kit_agent::{arg, text_arg, ApiError, Config, Reply};
use serde_json::{json, Value};
use std::path::PathBuf;

/// The socket folder's name and the variable naming another.
pub const SOCKET_NAME: &str = "if-20";
pub const DIR_ENV: &str = "IF20_AGENT_DIR";

/// The most requests the editor answers a frame.
pub const PER_FRAME: usize = 32;

/// The bridge program's name beside the application.
pub const BRIDGE: &str = if cfg!(windows) {
    "if20-mcp.exe"
} else {
    "if20-mcp"
};

/// Where instances publish their sockets.
pub fn dir() -> PathBuf {
    plugin_kit_agent::discovery::dir(SOCKET_NAME, DIR_ENV)
}

/// The bridge program beside the running one (the desktop application ships it there).
pub fn bridge_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let p = exe.parent()?.join(BRIDGE);
    p.is_file().then_some(p)
}

const INSTRUCTIONS: &str =
    "IF-20 is a Korg MS-20 (REV 1 and REV 2) synthesizer modelled from its circuit. \
Start with if20_describe: it lists every parameter you can read and set by id, with its value as \
the panel shows it. Set a parameter with if20_set, by normalized value (0..1) or by text as it is \
shown (\"5.5\", \"HI\", \"40 %\"). Presets: if20_presets lists them, if20_preset_load plays one. \
Macros: if20_macros reads the six macros' values and the knobs each moves.";

fn tool(
    name: &'static str,
    method: &'static str,
    runs: Runs,
    read_only: bool,
    description: &'static str,
    schema: Value,
) -> Tool {
    Tool {
        name,
        method,
        description,
        schema,
        read_only,
        runs,
    }
}

/// The IF-20's MCP configuration: its identity and tools.
pub fn config() -> Config {
    let none = json!({"type": "object", "properties": {}, "additionalProperties": false});
    Config {
        name: "if-20",
        version: env!("CARGO_PKG_VERSION"),
        instructions: INSTRUCTIONS,
        tools: vec![
            tool(
                "if20_instances",
                "instances",
                Runs::Bridge,
                true,
                "List the open IF-20 applications that allow agents.",
                none.clone(),
            ),
            tool(
                "if20_select",
                "select",
                Runs::Bridge,
                false,
                "Choose which open IF-20 the other tools operate.",
                json!({"type": "object", "properties": {"instance": {"type": "string"}},
                    "required": ["instance"], "additionalProperties": false}),
            ),
            tool(
                "if20_describe",
                "describe",
                Runs::Instance,
                true,
                "The IF-20's version and every parameter's id, name and value.",
                none.clone(),
            ),
            tool(
                "if20_get",
                "parameters.get",
                Runs::Instance,
                true,
                "Read one parameter by id (or every one without an id).",
                json!({"type": "object", "properties": {"id": {"type": "string"}},
                    "additionalProperties": false}),
            ),
            tool(
                "if20_set",
                "parameters.set",
                Runs::Instance,
                false,
                "Set a parameter by id: `value` normalized 0..1, or `text` as the panel shows it.",
                json!({"type": "object", "properties": {
                        "id": {"type": "string"},
                        "value": {"type": "number", "minimum": 0, "maximum": 1},
                        "text": {"type": "string"}},
                    "required": ["id"], "additionalProperties": false}),
            ),
            tool(
                "if20_presets",
                "presets.list",
                Runs::Instance,
                true,
                "List the factory and user presets.",
                none.clone(),
            ),
            tool(
                "if20_preset_load",
                "presets.load",
                Runs::Instance,
                false,
                "Play a preset by name (factory or user).",
                json!({"type": "object", "properties": {"name": {"type": "string"}},
                    "required": ["name"], "additionalProperties": false}),
            ),
            tool(
                "if20_macros",
                "macros",
                Runs::Instance,
                true,
                "The six macros' values and the knobs each moves, with depths.",
                none,
            ),
        ],
    }
}

/// What [`dispatch`] needs from the application (the editor gives it its parameters and the
/// host's setter).
pub trait Host {
    fn params(&self) -> &Ms20Params;
    /// Sets parameter `id` (one [`Ms20Params::has_id`] knows) to `normalized`, as one gesture.
    fn set(&mut self, id: &str, normalized: f32);
    /// The presets' names, factory first.
    fn presets(&self) -> Vec<(String, &'static str)>;
    /// Plays the preset named `name`; its name as shown, or why not.
    fn load_preset(&mut self, name: &str) -> Result<String, String>;
}

/// The ids an agent reads and sets ([`Ms20Params::has_id`]'s, in the panel's order).
pub fn ids(params: &Ms20Params) -> Vec<String> {
    params
        .param_map()
        .into_iter()
        .map(|(id, _, _)| id)
        .filter(|id| params.has_id(id))
        .collect()
}

fn describe_one(params: &Ms20Params, id: &str) -> Value {
    let norm = params.normalized_by_id(id);
    json!({
        "id": id,
        "value": params.text_by_id(id, norm),
        "normalized": norm,
        "default": params.text_by_id(id, params.default_normalized_by_id(id)),
    })
}

/// Answers an instance tool's `method` with `args`.
pub fn dispatch(method: &str, args: &Value, host: &mut dyn Host) -> Reply {
    match method {
        "describe" => {
            let params = host.params();
            let list: Vec<Value> = ids(params)
                .iter()
                .map(|id| describe_one(params, id))
                .collect();
            Ok(json!({"name": "IF-20", "version": env!("CARGO_PKG_VERSION"), "parameters": list}))
        }
        "parameters.get" => {
            let params = host.params();
            match arg(args, "id") {
                None => Ok(json!({"parameters": ids(params)
                    .iter()
                    .map(|id| describe_one(params, id))
                    .collect::<Vec<_>>()})),
                Some(Value::String(id)) if params.has_id(id) => Ok(describe_one(params, id)),
                Some(Value::String(id)) => Err(ApiError::params(format!("no parameter `{id}`"))),
                Some(_) => Err(ApiError::params("`id` must be a string")),
            }
        }
        "parameters.set" => {
            let id = text_arg(args, "id")?.to_string();
            if !host.params().has_id(&id) {
                return Err(ApiError::params(format!("no parameter `{id}`")));
            }
            let normalized = match (arg(args, "value"), arg(args, "text")) {
                (Some(v), None) => {
                    let v = v
                        .as_f64()
                        .filter(|v| v.is_finite() && (0.0..=1.0).contains(v))
                        .ok_or_else(|| ApiError::params("`value` must be a number 0..1"))?;
                    v as f32
                }
                (None, Some(Value::String(t))) => host
                    .params()
                    .normalized_from_text(&id, t)
                    .ok_or_else(|| ApiError::params(format!("`{t}` is not a value of `{id}`")))?,
                (None, Some(_)) => return Err(ApiError::params("`text` must be a string")),
                _ => return Err(ApiError::params("give either `value` or `text`")),
            };
            host.set(&id, normalized);
            Ok(describe_one(host.params(), &id))
        }
        "presets.list" => Ok(json!({"presets": host
            .presets()
            .into_iter()
            .map(|(name, kind)| json!({"name": name, "kind": kind}))
            .collect::<Vec<_>>()})),
        "presets.load" => {
            let name = text_arg(args, "name")?.to_string();
            host.load_preset(&name)
                .map(|shown| json!({"loaded": shown}))
                .map_err(ApiError::refused)
        }
        "macros" => {
            let params = host.params();
            let values = params.macro_targets();
            let list: Vec<Value> = (0..MACROS)
                .map(|m| {
                    json!({
                        "id": MACRO_IDS[m],
                        "value": values[m],
                        "moves": params.macro_patch.patch.assignments(m).into_iter()
                            .map(|(t, d)| json!({"knob": t.id(), "depth": d}))
                            .collect::<Vec<_>>(),
                    })
                })
                .collect();
            Ok(json!({"macros": list}))
        }
        other => Err(ApiError::new(
            plugin_kit_agent::codes::METHOD_NOT_FOUND,
            format!("unknown method `{other}`"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lfo::LfoModTarget;
    use std::collections::BTreeMap;

    /// The application stood in for: parameters, a record of what was set, two presets.
    struct Fake {
        params: Ms20Params,
        set: BTreeMap<String, f32>,
    }

    impl Host for Fake {
        fn params(&self) -> &Ms20Params {
            &self.params
        }
        fn set(&mut self, id: &str, normalized: f32) {
            self.set.insert(id.into(), normalized);
        }
        fn presets(&self) -> Vec<(String, &'static str)> {
            vec![("Init".into(), "factory"), ("Mine".into(), "user")]
        }
        fn load_preset(&mut self, name: &str) -> Result<String, String> {
            (name == "Init")
                .then(|| "Init".to_string())
                .ok_or_else(|| format!("no preset {name}"))
        }
    }

    fn fake() -> Fake {
        Fake {
            params: Ms20Params::default(),
            set: BTreeMap::new(),
        }
    }

    #[test]
    fn every_instance_tool_is_answered_and_every_schema_is_an_object() {
        let c = config();
        let mut names = std::collections::BTreeSet::new();
        for t in &c.tools {
            assert!(names.insert(t.name), "{} twice", t.name);
            assert_eq!(t.schema["type"], "object", "{}", t.name);
            assert!(t.name.starts_with("if20_"));
            if t.runs == Runs::Instance {
                let r = dispatch(t.method, &json!({}), &mut fake());
                if let Err(e) = r {
                    assert_ne!(
                        e.code,
                        plugin_kit_agent::codes::METHOD_NOT_FOUND,
                        "{} is not dispatched",
                        t.method
                    );
                }
            } else {
                assert!(matches!(t.method, "instances" | "select"), "{}", t.method);
            }
        }
        let e = dispatch("nope", &json!({}), &mut fake()).unwrap_err();
        assert_eq!(e.code, plugin_kit_agent::codes::METHOD_NOT_FOUND);
    }

    #[test]
    fn describe_get_and_set_by_value_or_text() {
        let mut f = fake();
        let d = dispatch("describe", &json!({}), &mut f).unwrap();
        let list = d["parameters"].as_array().unwrap();
        assert!(list.iter().any(|p| p["id"] == "lp_cut"));
        assert!(list.iter().any(|p| p["id"] == "macro6"));
        assert!(list.iter().any(|p| p["id"] == "quality_ultra"));
        // The host's own switch is the host's.
        assert!(!list.iter().any(|p| p["id"] == "bypass"));

        let g = dispatch("parameters.get", &json!({"id": "quality_hi"}), &mut f).unwrap();
        assert_eq!(g["value"], "LO");
        assert!(dispatch("parameters.get", &json!({"id": "bypass"}), &mut f).is_err());
        assert!(dispatch("parameters.get", &json!({"id": 3}), &mut f).is_err());

        dispatch(
            "parameters.set",
            &json!({"id": "lp_cut", "value": 0.25}),
            &mut f,
        )
        .unwrap();
        assert_eq!(f.set["lp_cut"], 0.25);
        dispatch(
            "parameters.set",
            &json!({"id": "quality_hi", "text": "HI"}),
            &mut f,
        )
        .unwrap();
        assert_eq!(f.set["quality_hi"], 1.0);
        dispatch(
            "parameters.set",
            &json!({"id": "macro2", "text": "40 %"}),
            &mut f,
        )
        .unwrap();
        assert!((f.set["macro2"] - 0.4).abs() < 1e-6);
        for bad in [
            json!({"id": "lp_cut"}),
            json!({"id": "lp_cut", "value": 2.0}),
            json!({"id": "lp_cut", "value": 0.5, "text": "5"}),
            json!({"id": "lp_cut", "text": "loud"}),
            json!({"id": "nope", "value": 0.5}),
            json!({"value": 0.5}),
        ] {
            assert!(dispatch("parameters.set", &bad, &mut f).is_err(), "{bad}");
        }
    }

    #[test]
    fn presets_and_macros_are_listed_and_loaded() {
        let mut f = fake();
        let l = dispatch("presets.list", &json!({}), &mut f).unwrap();
        assert_eq!(l["presets"][1]["kind"], "user");
        assert_eq!(
            dispatch("presets.load", &json!({"name": "Init"}), &mut f).unwrap()["loaded"],
            "Init"
        );
        let e = dispatch("presets.load", &json!({"name": "Gone"}), &mut f).unwrap_err();
        assert_eq!(e.code, plugin_kit_agent::codes::REFUSED);
        f.params
            .macro_patch
            .patch
            .assign(2, LfoModTarget::LpCut, 0.5)
            .unwrap();
        let m = dispatch("macros", &json!({}), &mut f).unwrap();
        assert_eq!(m["macros"].as_array().unwrap().len(), MACROS);
        assert_eq!(m["macros"][2]["moves"][0]["knob"], "lp_cut");
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn mcp_lists_the_tools_and_the_bridge_reaches_an_answering_instance() {
        use plugin_kit_agent::bridge::Bridge;
        use plugin_kit_agent::mcp::{serve, Backend};
        use plugin_kit_agent::server::Server;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;

        // MCP framing: initialize and tools/list through the bridge with no instance open.
        // A socket's path is short (about a hundred bytes): a deep temporary folder gives way
        // to `/tmp` on Unix.
        let mut base = std::env::temp_dir();
        if cfg!(unix) && base.as_os_str().len() > 48 && std::path::Path::new("/tmp").is_dir() {
            base = "/tmp".into();
        }
        let t = base.join(format!("if20a-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let dir = t.join("a");
        let mut bridge = Bridge::at(dir.clone(), config());
        let input = concat!(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            "\n"
        );
        let mut out = Vec::new();
        serve(&mut bridge, &config(), input.as_bytes(), &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("\"if-20\""), "{text}");
        for name in [
            "if20_describe",
            "if20_set",
            "if20_preset_load",
            "if20_macros",
        ] {
            assert!(text.contains(name), "{name} missing: {text}");
        }

        // An instance answering on its own thread, as the editor does each frame.
        let server = Server::start_in(&dir, "standalone", "t", config()).unwrap();
        let inbox = Arc::clone(server.inbox());
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = Arc::clone(&stop);
        let editor = std::thread::spawn(move || {
            let mut f = fake();
            while !stop2.load(Ordering::Acquire) {
                for _ in 0..PER_FRAME {
                    let Some(job) = inbox.take() else { break };
                    let r = dispatch(&job.method, &job.params, &mut f);
                    job.answer(r);
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        });
        let describe = config()
            .tools
            .into_iter()
            .find(|t| t.name == "if20_describe")
            .unwrap();
        let r = bridge.call(&describe, &json!({})).unwrap();
        assert_eq!(r["name"], "IF-20");
        stop.store(true, Ordering::Release);
        editor.join().unwrap();
        drop(server);
        let _ = std::fs::remove_dir_all(&t);
    }
}
