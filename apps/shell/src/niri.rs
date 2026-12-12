//! niri: what its own config says, so the shell matches the windows, and its
//! windows and workspaces, read live from its socket (`mp_ui::niri`).

use std::io::{BufRead, BufReader, Write};
use std::sync::Mutex;
use std::thread;

use iced::Subscription;
use mp_ui::niri::{ask, connect};
use serde_json::Value;

/// A window as niri reports it: only what the bar draws (which workspace holds it, and
/// its program for its picture there, `category.rs`; no name since the window name left
/// the bar, Noctalia Look step 2).
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub id: u64,
    pub workspace: Option<u64>,
    pub app_id: String,
    pub floating: bool,
}

/// A workspace as niri reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct Workspace {
    pub id: u64,
    pub idx: u64,
    pub output: String,
    pub active: bool,
    /// niri's focused workspace (one on all screens).
    pub focused: bool,
}

/// niri's windows (in opening order: niri's ids only grow) and workspaces.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Desktop {
    pub windows: Vec<Window>,
    pub workspaces: Vec<Workspace>,
    /// The front window, a Mac's front app (the bar's name item, Apple Look step 19):
    /// niri's focused window, kept while a surface of ours holds the keys. niri reports no
    /// window focused then (`niri.rs` `update_keyboard_focus`: a layer surface's focus
    /// unfocuses the window), and the name would go the moment its own menu opened; it
    /// goes once the window closes or its workspace loses the focus.
    pub focused: Option<u64>,
}

/// The latest `Desktop`, kept by the reader thread; the strip reads it when it draws.
pub static DESKTOP: Mutex<Desktop> = Mutex::new(Desktop { windows: Vec::new(), workspaces: Vec::new(), focused: None });

pub fn desktop() -> Desktop {
    DESKTOP.lock().unwrap().clone()
}

/// Fires whenever `DESKTOP` changes: only what the strip draws is kept in it, so a
/// window's new name wakes nothing (foot's title spinner sends about one a second while
/// Claude works, measured 2026-10-29). A thread waits on niri's event stream (one JSON
/// event per line, niri-ipc's documented protocol), so nothing runs between events.
pub fn events() -> Subscription<()> {
    Subscription::run(|| {
        crate::listener(|mut tx| {
            let stream = match connect().and_then(|mut s| s.write_all(b"\"EventStream\"\n").map(|()| s)) {
                Ok(s) => s,
                Err(e) => return eprintln!("mp-shell: niri socket: {e}"),
            };
            let mut sent = Desktop::default();
            // niri's reply ({"Ok":"Handled"}) comes first; `apply` skips it.
            for line in BufReader::new(stream).lines() {
                let Ok(event) = line.map(|l| serde_json::from_str::<Value>(&l).unwrap_or_default()) else { break };
                let mut d = DESKTOP.lock().unwrap();
                apply(&mut d, &event);
                if *d != sent {
                    sent = d.clone();
                    drop(d);
                    let _ = tx.try_send(());
                }
            }
            eprintln!("mp-shell: niri event stream ended");
        })
    })
}

fn window(w: &Value) -> Window {
    Window { id: w["id"].as_u64().unwrap_or(0), workspace: w["workspace_id"].as_u64(), app_id: w["app_id"].as_str().unwrap_or("").into(), floating: w["is_floating"].as_bool().unwrap_or(false) }
}

fn workspace(w: &Value) -> Workspace {
    Workspace {
        id: w["id"].as_u64().unwrap_or(0),
        idx: w["idx"].as_u64().unwrap_or(0),
        output: w["output"].as_str().unwrap_or("").into(),
        active: w["is_active"].as_bool().unwrap_or(false),
        focused: w["is_focused"].as_bool().unwrap_or(false),
    }
}

/// Folds one event in; events the strip doesn't use are skipped, so a newer
/// niri's new events change nothing.
fn apply(d: &mut Desktop, event: &Value) {
    let Some((name, e)) = event.as_object().and_then(|o| o.iter().next()) else { return };
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    match name.as_str() {
        "WorkspacesChanged" => {
            d.workspaces = list(&e["workspaces"]).iter().map(workspace).collect();
            d.workspaces.sort_by_key(|w| w.idx);
        }
        "WorkspaceActivated" => {
            let id = e["id"].as_u64();
            if let Some(output) = d.workspaces.iter().find(|w| Some(w.id) == id).map(|w| w.output.clone()) {
                for w in d.workspaces.iter_mut().filter(|w| w.output == output) {
                    w.active = Some(w.id) == id;
                }
            }
            if e["focused"].as_bool() == Some(true) {
                for w in &mut d.workspaces {
                    w.focused = Some(w.id) == id;
                }
            }
        }
        "WindowsChanged" => {
            let windows = list(&e["windows"]);
            if let Some(w) = windows.iter().find(|w| w["is_focused"].as_bool() == Some(true)) {
                d.focused = w["id"].as_u64();
            }
            d.windows = windows.iter().map(window).collect();
            d.windows.sort_by_key(|w| w.id);
        }
        "WindowOpenedOrChanged" => {
            if e["window"]["is_focused"].as_bool() == Some(true) {
                d.focused = e["window"]["id"].as_u64();
            }
            let w = window(&e["window"]);
            match d.windows.binary_search_by_key(&w.id, |o| o.id) {
                Ok(i) => d.windows[i] = w,
                Err(i) => d.windows.insert(i, w),
            }
        }
        "WindowClosed" => d.windows.retain(|w| Some(w.id) != e["id"].as_u64()),
        // `None` (a layer surface took the keys, or no window to focus) keeps the front
        // window till the check below lets it go.
        "WindowFocusChanged" => {
            if let Some(id) = e["id"].as_u64() {
                d.focused = Some(id);
            }
        }
        _ => {}
    }
    let front = d.focused.and_then(|id| d.windows.iter().find(|w| w.id == id)).and_then(|w| w.workspace);
    if !front.is_some_and(|ws| d.workspaces.iter().any(|w| w.id == ws && w.focused)) {
        d.focused = None;
    }
}

/// Whether a screen's current workspace shows a full-screen window (Caelestia's
/// `Notifs.hasFullscreen`, a notice's shorter time). niri 26.04 reports no
/// full-screen flag, so: a window exactly its screen's size. Asked on demand, on the
/// caller's thread (two requests on a connection of their own). `window`: only that one
/// (the bar's window menu, Enter / Exit Full Screen).
pub fn fullscreen(window: Option<u64>) -> bool {
    let (Some(outputs), Some(windows)) = (ask("Outputs"), ask("Windows")) else { return false };
    let d = desktop();
    windows.as_array().into_iter().flatten().filter(|w| window.is_none_or(|id| w["id"].as_u64() == Some(id))).any(|w| {
        let Some(ws) = d.workspaces.iter().find(|ws| ws.active && Some(ws.id) == w["workspace_id"].as_u64()) else { return false };
        let (screen, size) = (&outputs[&ws.output]["logical"], &w["layout"]["window_size"]);
        size[0].as_u64().is_some_and(|x| Some(x) == screen["width"].as_u64()) && size[1].as_u64().is_some_and(|y| Some(y) == screen["height"].as_u64())
    })
}

/// niri's active screen by name (`DP-1`): the mouse's, by focus-follows-mouse. Asked on
/// the caller's thread.
pub fn focused_output() -> Option<String> {
    ask("FocusedOutput")?["name"].as_str().map(String::from)
}

/// niri's windows with their names, asked on the caller's thread (the bar keeps no names:
/// a renamed window wakes nothing, `Window`): id, workspace, program and name.
pub fn named_windows() -> Vec<(u64, Option<u64>, String, String)> {
    let Some(Value::Array(windows)) = ask("Windows") else { return Vec::new() };
    let name = |w: &Value, k: &str| w[k].as_str().unwrap_or_default().to_string();
    windows.iter().filter_map(|w| Some((w["id"].as_u64()?, w["workspace_id"].as_u64(), name(w, "app_id"), name(w, "title")))).collect()
}

/// niri's screens by name (`DP-1`): its model (`LG ULTRAGEAR+`) and its size in
/// logical pixels; asked on the caller's thread.
pub fn screens() -> Vec<(String, String, u64)> {
    let Some(Value::Object(outputs)) = ask("Outputs") else { return Vec::new() };
    let mut out: Vec<(String, String, u64)> = outputs
        .iter()
        .map(|(name, o)| {
            let size = |k: &str| o["logical"][k].as_u64().unwrap_or(0);
            (name.clone(), o["model"].as_str().unwrap_or(name).trim().to_string(), size("width") * size("height"))
        })
        .collect();
    out.sort();
    out
}

/// Each screen's plug (`DP-2`) and its own name (`mp_ui::niri::screen_name`), the one to save.
pub fn screen_ids() -> Vec<(String, String)> {
    let Some(Value::Object(outputs)) = ask("Outputs") else { return Vec::new() };
    outputs.iter().map(|(plug, o)| (plug.clone(), mp_ui::niri::screen_name(o))).collect()
}

/// The window under the pointer gets the keys, off the drawing thread: what
/// focus-follows-mouse would have done. The pointer is read on our `surface` (none when
/// it is not on it: nothing done), `place` puts it on screen `output` (else niri's active
/// one, the pointer's) from the screen's width, or none to leave the keys be. niri moves the keys only when the pointer crosses into a window, so
/// when a see-through sheet of ours spanning the screen goes from under a resting
/// pointer (the left panel's or the music box's while you type) they went back to the
/// window crossed on the way in, not the one under the pointer (his find 2026-11-23;
/// memory `reference_niri_layer_keyboard_focus`). Each window's tile from niri's own
/// list (`tile_pos_in_workspace_view`: from the screen's top left, niri's whole-screen
/// workspace view; measured 2026-11-23: windows at 15, 55 = strip 8 + gap 7, bar 48 +
/// gap 7), on the screen's shown workspace, a floating one first (drawn over the rest).
/// On no window (the bar, the frame, a gap): nothing.
/// Also when one of ours holding the keys is shut on purpose (Esc, its shortcut) with
/// the pointer resting on it (his pick 2026-11-23, the sweep of the same bug).
pub fn focus_under(surface: iced::window::Id, output: Option<String>, place: impl FnOnce(iced::Point, f32) -> Option<iced::Point> + Send + 'static) {
    let Some(on) = mp_ui::drop::pointer_on(surface) else { return };
    thread::spawn(move || {
        let Some(output) = output.or_else(focused_output) else { return };
        let width = ask("Outputs").and_then(|o| o[&output]["logical"]["width"].as_f64()).unwrap_or(0.0) as f32;
        let Some(at) = place(on, width) else { return };
        let Some(shown) = desktop().workspaces.into_iter().find(|w| w.active && w.output == output).map(|w| w.id) else { return };
        let Some(Value::Array(windows)) = ask("Windows") else { return };
        let holds = |w: &&Value| {
            let (pos, size) = (&w["layout"]["tile_pos_in_workspace_view"], &w["layout"]["tile_size"]);
            let n = |v: &Value, i: usize| v[i].as_f64().map(|f| f as f32);
            matches!((n(pos, 0), n(pos, 1), n(size, 0), n(size, 1)), (Some(x), Some(y), Some(w), Some(h)) if (x..x + w).contains(&at.x) && (y..y + h).contains(&at.y))
        };
        let under = windows.iter().filter(|w| w["workspace_id"].as_u64() == Some(shown)).filter(holds).max_by_key(|w| w["is_floating"].as_bool());
        if let Some(id) = under.and_then(|w| w["id"].as_u64())
            && let Err(e) = mp_ui::niri::act(serde_json::json!({ "FocusWindow": { "id": id } }))
        {
            eprintln!("mp-shell: niri focus: {e}");
        }
    });
}

/// Asks niri to do something (`{"FocusWindow":{"id":3}}`), off the drawing thread
/// (`mp_ui::niri::act` waits for niri's answer).
pub fn act(action: Value) {
    thread::spawn(move || {
        if let Err(e) = mp_ui::niri::act(action) {
            eprintln!("mp-shell: niri action: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn events_fold_in() {
        let mut d = Desktop::default();
        apply(&mut d, &json!({ "Ok": "Handled" }));
        apply(
            &mut d,
            &json!({ "WorkspacesChanged": { "workspaces": [
            { "id": 7, "idx": 2, "output": "DP-1", "is_active": false },
            { "id": 5, "idx": 1, "output": "DP-1", "is_active": true },
            { "id": 9, "idx": 1, "output": "DP-2", "is_active": true },
        ] } }),
        );
        assert_eq!(d.workspaces.iter().map(|w| w.id).collect::<Vec<_>>(), [5, 9, 7]);
        // Activating one switches off only its own screen's others.
        apply(&mut d, &json!({ "WorkspaceActivated": { "id": 7, "focused": true } }));
        assert_eq!(d.workspaces.iter().filter(|w| w.active).map(|w| w.id).collect::<Vec<_>>(), [9, 7]);

        apply(&mut d, &json!({ "WindowsChanged": { "windows": [{ "id": 4, "title": "b", "workspace_id": 7 }, { "id": 2, "title": "a", "workspace_id": 5 }] } }));
        apply(&mut d, &json!({ "WindowOpenedOrChanged": { "window": { "id": 3, "title": "c", "workspace_id": 5 } } }));
        assert_eq!(d.windows.iter().map(|w| (w.id, w.workspace)).collect::<Vec<_>>(), [(2, Some(5)), (3, Some(5)), (4, Some(7))]);
        // A new name alone changes nothing the strip draws; a move does.
        let before = d.clone();
        apply(&mut d, &json!({ "WindowOpenedOrChanged": { "window": { "id": 3, "title": "renamed", "workspace_id": 5 } } }));
        assert_eq!(d, before);
        apply(&mut d, &json!({ "WindowOpenedOrChanged": { "window": { "id": 3, "title": "renamed", "workspace_id": 9 } } }));
        assert_ne!(d, before);
        apply(&mut d, &json!({ "WindowClosed": { "id": 2 } }));
        apply(&mut d, &json!({ "SomethingNewer": { "id": 2 } }));
        assert_eq!(d.windows.iter().map(|w| w.id).collect::<Vec<_>>(), [3, 4]);
    }

    /// The front window stays while a surface of ours holds the keys (niri: no window
    /// focused), goes with its workspace's focus or its closing.
    #[test]
    fn the_front_window_outlasts_our_own_keys() {
        let mut d = Desktop::default();
        apply(&mut d, &json!({ "WorkspacesChanged": { "workspaces": [{ "id": 5, "idx": 1, "output": "DP-1", "is_active": true, "is_focused": true }, { "id": 6, "idx": 2, "output": "DP-1", "is_active": false, "is_focused": false }] } }));
        apply(&mut d, &json!({ "WindowsChanged": { "windows": [{ "id": 2, "workspace_id": 5, "is_focused": false }, { "id": 3, "workspace_id": 5, "is_focused": true, "is_floating": true }] } }));
        assert_eq!(d.focused, Some(3));
        assert!(d.windows[1].floating);
        apply(&mut d, &json!({ "WindowFocusChanged": { "id": 2 } }));
        apply(&mut d, &json!({ "WindowFocusChanged": { "id": null } }));
        assert_eq!(d.focused, Some(2));
        // To the empty workspace: nothing in front.
        apply(&mut d, &json!({ "WorkspaceActivated": { "id": 6, "focused": true } }));
        assert_eq!(d.focused, None);
        apply(&mut d, &json!({ "WorkspaceActivated": { "id": 5, "focused": true } }));
        apply(&mut d, &json!({ "WindowFocusChanged": { "id": 3 } }));
        apply(&mut d, &json!({ "WindowClosed": { "id": 3 } }));
        assert_eq!(d.focused, None);
    }
}
