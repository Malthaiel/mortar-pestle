//! niri's socket, for every app (niri-ipc's documented protocol: one JSON line each way):
//! a question (`"Windows"`), an action (`{"FocusWindow":{"id":3}}`), a program started as
//! niri's child (`spawn`, as the Start menu starts programs), a program's open window by
//! its app id. Each asked on the caller's thread, on a connection of its own; the strip's
//! event stream opens its own with `connect` (once it streams it takes no more requests).
//! The strip, Settings and the File Explorer each had their own copy until Notes became
//! the fourth user (M&P Notes plan step 1).

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;

use serde_json::{Value, json};

/// A connection to niri.
pub fn connect() -> std::io::Result<UnixStream> {
    let socket = std::env::var_os("NIRI_SOCKET").ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "niri isn't running"))?;
    UnixStream::connect(socket)
}

/// One request: its reply's `Ok`, or what niri said went wrong.
fn request(request: &Value) -> Result<Value, String> {
    let mut socket = connect().map_err(|e| e.to_string())?;
    socket.write_all(format!("{request}\n").as_bytes()).map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(socket).read_line(&mut line).map_err(|e| e.to_string())?;
    let mut reply: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
    match reply.get_mut("Ok") {
        Some(ok) => Ok(ok.take()),
        None => Err(reply["Err"].as_str().map_or_else(|| line.trim().to_string(), String::from)),
    }
}

/// A question (`"Outputs"`, `"Windows"`): its answer, none when niri didn't give one.
pub fn ask(what: &str) -> Option<Value> {
    request(&Value::from(what)).ok()?.get_mut(what).map(Value::take)
}

/// A screen's own name from its entry in `ask("Outputs")`: maker and model, `LG Electronics LG
/// ULTRAGEAR+`. Save this, never the plug (`DP-2`): a cable moved to another socket takes the
/// plug's name to the other screen (the two swapped at a start, 2026-11-23, and the replay's
/// saved `DP-1` filmed the small one). No serial: our X bridge, which reads Settings' main
/// screen pick, hears none (niri's wl_output says `make - model - plug`), so two identical
/// screens share one name.
pub fn screen_name(output: &Value) -> String {
    let field = |k: &str| output[k].as_str().unwrap_or("Unknown").trim().to_owned();
    format!("{} {}", field("make"), field("model"))
}

/// An action (`json!({"FocusWindow": {"id": 3}})`), done when it returns.
pub fn act(action: Value) -> Result<(), String> {
    request(&json!({ "Action": action })).map(|_| ())
}

/// A program started by niri, so it is niri's child, not ours.
pub fn spawn(command: Vec<String>) -> Result<(), String> {
    act(json!({ "Spawn": { "command": command } }))
}

/// The first window of the program named `app_id`, as niri lists it (`id`, `pid`,
/// `is_focused`, `workspace_id`...); with `pid`, only that process's.
pub fn window(app_id: &str, pid: Option<u32>) -> Option<Value> {
    let windows = ask("Windows")?;
    windows.as_array()?.iter().find(|w| w["app_id"] == app_id && pid.is_none_or(|p| w["pid"].as_u64() == Some(u64::from(p)))).cloned()
}

/// Brings the window of the program named `app_id` forward (a second start of a
/// one-window app): that window as niri listed it (its `pid`, to tell it more), none
/// when none is open.
pub fn focus(app_id: &str) -> Option<Value> {
    let w = window(app_id, None)?;
    if let Err(e) = act(json!({ "FocusWindow": { "id": w["id"] } })) {
        eprintln!("{app_id}: niri didn't bring the window forward: {e}");
    }
    Some(w)
}
