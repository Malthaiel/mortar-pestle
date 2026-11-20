//! Settings (Settings Window plan): one small window with one page, started on demand
//! (the Start menu's list; the bar's cog and Super+I at step 3) and gone when its
//! window closes (Super+Q, or Esc: windows have no title strip since Search Look
//! step 1). A second start brings the open window forward and ends.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::process::Command;

use iced::widget::{column, container, mouse_area, row, text};
use iced::{Alignment, Color, Element, Length, Size, Subscription, Task, mouse, window};
use mp_ui::bar::{self, Bar};
use mp_ui::colours::{self, Colours};
use mp_ui::icon::{self, Set};
use mp_ui::style::{BODY, GAP_1, GAP_2, HEADER, LINE_TIGHT, PANEL_PAD, SMALL};
use mp_ui::{FONT_TTF, MEDIUM};
use serde_json::{Value, json};

/// The window's name to niri (its window rules match it).
const APP_ID: &str = "mp-settings";
/// Noctalia's Settings window size (`settings_window.cpp:58-63`); niri tiles it at its
/// own column width unless a rule floats it.
const SIZE: Size = Size::new(1280.0, 600.0);

fn main() -> iced::Result {
    mp_ui::only_our_font();
    colours::hold();
    if let Some(id) = open_window() {
        niri(json!({ "Action": { "FocusWindow": { "id": id } } }));
        return Ok(());
    }
    iced::daemon(Settings::new, Settings::update, Settings::view)
        .title(|_: &Settings, _| "Settings".to_string())
        .subscription(Settings::subscription)
        .style(|s: &Settings, _| iced::theme::Style { background_color: s.colours.ground, text_color: s.colours.ink })
        .settings(iced::Settings { fonts: vec![FONT_TTF.into()], default_font: MEDIUM, default_text_size: BODY.into(), ..Default::default() })
        .run()
}

/// One request on niri's socket (niri-ipc's protocol: one JSON line each way): the
/// reply's `Ok`.
fn niri(request: Value) -> Option<Value> {
    let mut socket = UnixStream::connect(std::env::var_os("NIRI_SOCKET")?).ok()?;
    socket.write_all(format!("{request}\n").as_bytes()).ok()?;
    let mut line = String::new();
    BufReader::new(socket).read_line(&mut line).ok()?;
    let mut reply: Value = serde_json::from_str(&line).ok()?;
    Some(reply["Ok"].take())
}

/// The open Settings window's niri id, if one is open.
fn open_window() -> Option<u64> {
    niri(json!("Windows"))?["Windows"].as_array()?.iter().find(|w| w["app_id"] == APP_ID)?["id"].as_u64()
}

struct Settings {
    colours: Colours,
    /// The saved pick as the apps read it: it moves on the tap, not on the press.
    set: Set,
}

#[derive(Debug, Clone)]
enum Message {
    Pick(Set),
    Colours,
    /// Esc: the window closes.
    Close(window::Id),
    Closed,
}

impl Settings {
    fn new() -> (Self, Task<Message>) {
        let platform_specific = window::settings::PlatformSpecific { application_id: APP_ID.into(), ..Default::default() };
        let (_, open) = window::open(window::Settings { size: SIZE, platform_specific, ..Default::default() });
        (Self { colours: colours::load(), set: icon::set() }, open.discard())
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            // Saved, then every app told, this one too (`Colours`), so the accent shows
            // what the apps read.
            Message::Pick(set) if set != self.set => match icon::save(set) {
                Ok(()) => {
                    std::thread::spawn(|| {
                        if let Err(e) = Command::new("mp-theme").arg("tap").status() {
                            eprintln!("mp-settings: mp-theme tap: {e}");
                        }
                    });
                }
                Err(e) => eprintln!("mp-settings: saving the icon pick: {e}"),
            },
            Message::Pick(_) => {}
            Message::Colours => {
                self.set = icon::reload();
                self.colours = colours::load();
            }
            Message::Close(id) => return window::close(id),
            Message::Closed => return iced::exit(),
        }
        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        let esc = iced::event::listen_with(|event, _, id| match event {
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape), .. }) => Some(Message::Close(id)),
            _ => None,
        });
        Subscription::batch([window::close_events().map(|_| Message::Closed), colours::changes().map(|()| Message::Colours), esc])
    }

    /// The Look page: its title, then one row, the name and its note on the left, the
    /// two sets on the default button bar on the right, its accent on the saved one.
    fn view(&self, _: window::Id) -> Element<'_, Message> {
        let c = self.colours;
        let word = |words: &'static str, colour: Color| container(text(words).size(BODY).line_height(LINE_TIGHT).color(colour)).padding([0.0, GAP_2]).height(bar::SLOT).align_y(Alignment::Center);
        let sets = [(Set::Boxicons, "Boxicons"), (Set::Tabler, "Tabler")];
        let plain = sets.iter().map(|&(set, words)| mouse_area(word(words, c.ink)).on_press(Message::Pick(set)).interaction(mouse::Interaction::Pointer).into()).collect();
        let lit = sets.iter().map(|&(_, words)| word(words, c.ink).into()).collect();
        let switch = Bar::new(plain, lit, sets.iter().position(|&(set, _)| set == self.set), None, &c).across();
        let name = column![text("Icons").size(BODY).line_height(LINE_TIGHT).color(c.ink), text("The pictures on the bar, in the menus and in the apps").size(SMALL).line_height(LINE_TIGHT).color(c.muted),].spacing(GAP_1);
        let icons = row![container(name).width(Length::Fill), switch].align_y(Alignment::Center);
        let page = column![text("Look").size(HEADER).line_height(LINE_TIGHT).color(c.ink), icons].spacing(GAP_2);
        container(page).padding(PANEL_PAD).width(Length::Fill).height(Length::Fill).into()
    }
}
