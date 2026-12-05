//! The Language & region page's weather place (his ask 2026-12-02, "Town search box",
//! in Caelestia's coming-soon card's spot): a town typed is looked up on Photon
//! (photon.komoot.io, OpenStreetMap's places, made for results while typing: his pick
//! over Nominatim, which forbids it, and Open-Meteo, non-commercial only), one ask a
//! short pause after the last letter; a town picked asks the US weather service for the
//! stations round it (`/points`, then its `observationStations`) and keeps the nearest,
//! measured from their places (the list's order is not promised). The station's letters
//! and the town go in `~/.config/mp-shell/weather` (two lines), which the bar reads on
//! the tap that follows (`weather::Weather::moved`). The computer's time zone follows the
//! town (his pick 2026-12-03; Caelestia has none): `/points` names the town's zone, set
//! with `timedatectl` (no password box on this desktop: dots' polkit rule
//! `50-mp-timezone.rules` lets an admin at the screen set it); every app re-reads it on
//! that tap (`mp_ui::time::region::reload`).

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use iced::Task;
use mp_ui::time;
use mp_ui::web::{Value, json};

use crate::Message;

/// The pause after the last letter before a town is looked up (fair use: one ask a word,
/// not a letter).
const PAUSE: Duration = Duration::from_millis(350);
/// Towns shown for a search.
const SHOWN: usize = 5;

#[derive(Debug, Clone)]
pub struct Town {
    pub name: String,
    pub state: String,
    lat: f64,
    lon: f64,
}

/// What the box is waiting on, or why it stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doing {
    Looking,
    Finding,
    Failed(&'static str),
}

#[derive(Default)]
pub struct Place {
    /// The station file's lines: its letters, the town it was picked by.
    pub station: Option<String>,
    pub town: Option<String>,
    pub query: String,
    pub found: Vec<Town>,
    pub doing: Option<Doing>,
}

fn file() -> PathBuf {
    mp_ui::colours::config_dir().join("mp-shell/weather")
}

impl Place {
    /// The station file read (the page picked).
    pub fn read(&mut self) {
        let saved = std::fs::read_to_string(file()).unwrap_or_default();
        let mut lines = saved.lines().map(str::trim).filter(|l| !l.is_empty());
        (self.station, self.town) = (lines.next().map(str::to_owned), lines.next().map(str::to_owned));
    }

    /// The Location row's note.
    pub fn note(&self) -> String {
        match (&self.station, &self.town) {
            (Some(s), Some(t)) => format!("{t} (station {s})"),
            (Some(s), None) => format!("Station {s}"),
            _ => "None: the top bar shows no weather".into(),
        }
    }

    /// A letter typed: a search after the pause, if no other letter comes.
    pub fn typed(&mut self, query: String) -> Task<Message> {
        self.query = query;
        self.found.clear();
        self.doing = None;
        if self.query.trim().chars().count() < 2 {
            return Task::none();
        }
        let q = self.query.clone();
        mp_ui::off(
            move || {
                std::thread::sleep(PAUSE);
                q
            },
            |q| Message::TownPaused(q.unwrap_or_default()),
        )
    }

    /// The pause over: the search, if the words are still those typed.
    pub fn paused(&mut self, q: String) -> Task<Message> {
        if q != self.query {
            return Task::none();
        }
        self.doing = Some(Doing::Looking);
        mp_ui::off(
            move || (q.clone(), search(&q)),
            |got| match got {
                Some((q, found)) => Message::Towns(q, found),
                None => Message::Towns(String::new(), Err("The place search stopped")),
            },
        )
    }

    /// Photon's answer, if it is for the words in the box.
    pub fn got(&mut self, q: &str, found: Result<Vec<Town>, &'static str>) {
        if q != self.query {
            return;
        }
        match found {
            Ok(found) if found.is_empty() => self.doing = Some(Doing::Failed("No towns found")),
            Ok(found) => (self.found, self.doing) = (found, None),
            Err(why) => self.doing = Some(Doing::Failed(why)),
        }
    }

    /// Town `i` picked: its nearest station asked for.
    pub fn pick(&mut self, i: usize) -> Task<Message> {
        let Some(town) = self.found.get(i).cloned() else { return Task::none() };
        self.doing = Some(Doing::Finding);
        let found = move || nearest(&town).map(|(station, zone)| (station, format!("{}, {}", town.name, town.state), zone.is_some_and(|z| set_zone(&z))));
        mp_ui::off(found, |got| Message::Station(got.unwrap_or(Err("The station search stopped"))))
    }

    /// The nearest station found: saved, the box emptied. True when saved (then the
    /// caller taps, so the bar reads it).
    /// `zoned`: the time zone followed it (else the foot says it didn't).
    pub fn station(&mut self, got: Result<(String, String, bool), &'static str>) -> bool {
        match got {
            Ok((station, town, zoned)) => match mp_save::save(file(), format!("{station}\n{town}\n")) {
                Ok(()) => {
                    let doing = (!zoned).then_some(Doing::Failed("Weather saved; the time zone couldn't change"));
                    (self.station, self.town, self.doing) = (Some(station), Some(town), doing);
                    self.query.clear();
                    self.found.clear();
                    true
                }
                Err(e) => {
                    eprintln!("mp-settings: saving the weather place: {e}");
                    self.doing = Some(Doing::Failed("Couldn't save the place"));
                    false
                }
            },
            Err(why) => {
                self.doing = Some(Doing::Failed(why));
                false
            }
        }
    }
}

/// US towns by name on Photon, the same town once (it lists a place's outline and its
/// middle point alike).
fn search(q: &str) -> Result<Vec<Town>, &'static str> {
    let query = format!("q={q}");
    let answer = json(&["--get", "--data-urlencode", &query, "--data", "limit=20&lang=en&layer=city&osm_tag=place", "https://photon.komoot.io/api/"]).ok_or("Couldn't reach the place search")?;
    let mut towns: Vec<Town> = Vec::new();
    for f in answer["features"].as_array().into_iter().flatten() {
        let (p, at) = (&f["properties"], &f["geometry"]["coordinates"]);
        if p["countrycode"].as_str() != Some("US") {
            continue;
        }
        let (Some(name), Some(state), Some(lon), Some(lat)) = (p["name"].as_str(), p["state"].as_str(), at[0].as_f64(), at[1].as_f64()) else { continue };
        if !towns.iter().any(|t| t.name == name && t.state == state) {
            towns.push(Town { name: name.into(), state: state.into(), lat, lon });
        }
    }
    towns.truncate(SHOWN);
    Ok(towns)
}

/// The weather service's station nearest the town: its letters.
/// And the town's time zone ("America/Chicago"), as the weather service names it.
fn nearest(town: &Town) -> Result<(String, Option<String>), &'static str> {
    let points = json(&[&format!("https://api.weather.gov/points/{:.4},{:.4}", town.lat, town.lon)]).ok_or("No weather station near it")?;
    let zone = points["properties"]["timeZone"].as_str().map(str::to_owned);
    let list = points["properties"]["observationStations"].as_str().ok_or("No weather station near it")?;
    let stations = json(&[list]).ok_or("Couldn't reach the weather service")?;
    // Near enough flat for a town's few miles: a degree of longitude shrinks with latitude.
    let away = |f: &Value| -> Option<f64> {
        let at = &f["geometry"]["coordinates"];
        let (dx, dy) = ((at[0].as_f64()? - town.lon) * town.lat.to_radians().cos(), at[1].as_f64()? - town.lat);
        Some(dx * dx + dy * dy)
    };
    let all = stations["features"].as_array().ok_or("No weather station near it")?;
    let best = all.iter().filter_map(|f| Some((away(f)?, f["properties"]["stationIdentifier"].as_str()?))).min_by(|a, b| a.0.total_cmp(&b.0));
    best.map(|(_, id)| (id.to_owned(), zone)).ok_or("No weather station near it")
}

/// The computer's time zone set to `zone`; false when it refused (timedated checks the
/// name against the zone files itself).
fn set_zone(zone: &str) -> bool {
    match mp_child::child(&mut Command::new("timedatectl")).args(["--no-ask-password", "set-timezone", zone]).output() {
        Ok(out) if out.status.success() => true,
        Ok(out) => {
            eprintln!("mp-settings: timedatectl set-timezone {zone}: {}", String::from_utf8_lossy(&out.stderr).trim());
            false
        }
        Err(e) => {
            eprintln!("mp-settings: timedatectl: {e}");
            false
        }
    }
}

/// The Time zone row's note: "Central time (America/Chicago)" over what sets it, read
/// fresh (`region::reload` re-reads the zone `set_zone` may have just changed).
pub fn zone() -> String {
    time::region::reload();
    let id = std::fs::read_link("/etc/localtime").ok().and_then(|p| Some(p.to_str()?.split_once("zoneinfo/")?.1.to_owned()));
    let letters = time::zone_letters(&time::now()).unwrap_or_default();
    let name = named(&letters);
    let zone = id.map_or_else(|| name.to_owned(), |id| format!("{name} ({id})"));
    format!("{zone}\nFollows your weather town")
}

/// A US zone's letters ("CST", "CDT") as people say it; any other its letters.
fn named(letters: &str) -> &str {
    match letters.strip_suffix("ST").or_else(|| letters.strip_suffix("DT")) {
        Some("E") => "Eastern time",
        Some("C") => "Central time",
        Some("M") => "Mountain time",
        Some("P") => "Pacific time",
        Some("AK") => "Alaska time",
        Some("H") => "Hawaii time",
        Some("A") => "Atlantic time",
        _ => letters,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn zone_letters_read_as_people_say_them() {
        assert_eq!(super::named("CST"), "Central time");
        assert_eq!(super::named("CDT"), "Central time");
        assert_eq!(super::named("AKDT"), "Alaska time");
        assert_eq!(super::named("JST"), "JST");
        assert_eq!(super::named("UTC"), "UTC");
    }
}
