//! The bar ripple's feed (plan "Bar Ripple", 2026-12-04, his ask: hakuspace's top bar ripple
//! biting into the windows under it, which stay put): while the music plays, hakuspace's stereo
//! cava bars (32 a side, the left side reversed so the bass meets in the middle) go to our niri
//! 60 times a second; niri draws the wave under the top bar and the dent it makes in the
//! windows (`~/Code/niri`, `src/ripple.rs`). Its own thread, reading everything live when it needs it: playing or not
//! from the sound tap, the screens from niri, the room under the bar from `blob::Frame::read`,
//! the colour from the theme (the bar's `surface`).

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use iced::Size;
use serde_json::{Value, json};

use super::cava::{self, Cava};

/// hakuspace's 64 bars, half a side.
const SIDE: usize = 32;
/// cava's own `noise_reduction` (77), which hakuspace runs it with.
const NOISE: f64 = 0.77;
/// How often a quiet tap is looked at (a 64-byte read).
const IDLE: Duration = Duration::from_millis(250);
/// How often the screens' rooms and the colour are read again while it plays.
const SHAPES: Duration = Duration::from_secs(1);
/// The frame's shadow sent to niri, one value a logical pixel out (its table's length).
const SHADE: usize = 32;

/// Set on each Settings tap (`retap`): the feed reads its switch, size and colours again.
static RETAP: AtomicBool = AtomicBool::new(false);

/// Settings saved something (`mp-theme tap`): the switch, size and colours are read again.
pub fn retap() {
    RETAP.store(true, Ordering::Relaxed);
}

/// Starts the feed, once.
pub fn start() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        if let Err(e) = thread::Builder::new().name("ripple".into()).spawn(run) {
            eprintln!("mp-shell: ripple: {e}");
        }
    });
}

/// One kept connection to niri: each message is a line, each answer a line read back so the
/// socket never fills.
struct Niri {
    write: UnixStream,
    read: BufReader<UnixStream>,
}

enum Sent {
    Ok,
    /// A niri without the ripple (CachyOS's, the backup) can't read the message.
    Unknown,
    Failed,
}

fn send(niri: &mut Option<Niri>, message: &Value) -> Sent {
    if niri.is_none() {
        *niri = mp_ui::niri::connect().ok().and_then(|s| Some(Niri { read: BufReader::new(s.try_clone().ok()?), write: s }));
    }
    let Some(n) = niri else { return Sent::Failed };
    let mut line = String::new();
    if writeln!(n.write, "{message}").is_err() || !n.read.read_line(&mut line).is_ok_and(|k| k > 0) {
        *niri = None;
        return Sent::Failed;
    }
    if line.starts_with("{\"Ok\"") { Sent::Ok } else { Sent::Unknown }
}

/// Where the wave hangs on each screen, its colour, size (Settings') and the frame's shadow,
/// read now.
fn shapes(niri: &mut Option<Niri>) -> Sent {
    let Some(Value::Object(outputs)) = mp_ui::niri::ask("Outputs") else { return Sent::Failed };
    let colours = mp_ui::colours::load();
    let surface = colours.surface;
    let shadow = mp_ui::blob::Shadow::of(&colours);
    let shade: Vec<f32> = (0..SHADE).map(|d| shadow.edge(d as f32)).collect();
    let height = mp_ui::parts::ripple_size();
    let mut sent = Sent::Ok;
    for (name, o) in outputs {
        let l = &o["logical"];
        let (Some(w), Some(h)) = (l["width"].as_f64(), l["height"].as_f64()) else { continue };
        let room = mp_ui::blob::Frame::read(Size::new(w as f32, h as f32)).room;
        let color = [surface.r, surface.g, surface.b, surface.a];
        sent = send(niri, &json!({"RippleShape": {"output": name, "x": room.x, "y": room.y, "width": room.width, "color": color, "height": height, "shade": shade}}));
        if !matches!(sent, Sent::Ok) {
            break;
        }
    }
    sent
}

fn run() {
    let mut tap = mp_tap::Reader::default();
    let mut sides: Option<[Cava<SIDE>; 2]> = None;
    let (mut left, mut right) = (vec![0.0; 1024], vec![0.0; 1024]);
    let mut niri = None;
    let mut live = false;
    let mut shaped = Instant::now();
    let mut on = mp_ui::parts::on(mp_ui::parts::RIPPLE);
    let frame = Duration::from_secs_f64(1.0 / cava::RATE);
    loop {
        let tick = Instant::now();
        let retapped = RETAP.swap(false, Ordering::Relaxed);
        if retapped {
            on = mp_ui::parts::on(mp_ui::parts::RIPPLE);
        }
        // Switched off in Settings: as quiet as no music.
        let Some(heard) = tap.heard_side(&mut left, 0).filter(|h| on && h.live) else {
            if live {
                send(&mut niri, &json!({"RippleBars": {"bars": [], "live": false}}));
                live = false;
            }
            thread::sleep(IDLE);
            continue;
        };
        if sides.as_ref().is_none_or(|s| s[0].rate != heard.rate) {
            let new = || Cava::<SIDE>::new(heard.rate).noise(NOISE);
            let s = [new(), new()];
            // The longest transform's samples, read from the next frame on.
            left = vec![0.0; s[0].samples.len()];
            right = left.clone();
            sides = Some(s);
            continue;
        }
        tap.heard_side(&mut right, 1);
        let Some([l, r]) = sides.as_mut() else { continue };
        l.samples.copy_from_slice(&left);
        r.samples.copy_from_slice(&right);
        let bars: Vec<f32> = l.frame().iter().rev().chain(r.frame().iter()).map(|&b| b as f32).collect();

        if !live || retapped || shaped.elapsed() >= SHAPES {
            shaped = Instant::now();
            if let Sent::Unknown = shapes(&mut niri) {
                eprintln!("mp-shell: ripple: this niri has no bar ripple (not ours); off until the shell restarts");
                return;
            }
        }
        live = matches!(send(&mut niri, &json!({"RippleBars": {"bars": bars, "live": true}})), Sent::Ok);
        thread::sleep(frame.saturating_sub(tick.elapsed()));
    }
}
