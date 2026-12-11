//! M&P Terminal (M&P Terminal plan, step 1): one window with one tab running his login
//! shell, drawn by iced_term (alacritty's terminal engine in an iced widget, our copy in
//! `patches/iced_term`) in Apple's system colours on the desktop's window ground.

use iced::widget::container;
use iced::{Element, Font, Subscription, Task, window};
use iced_term::actions::Action;
use iced_term::settings::{BackendSettings, FontSettings, Settings, ThemeSettings};
use iced_term::{ColorPalette, Command, Event, Terminal, TerminalView};
use mp_ui::colours::{self, Colours};
use std::collections::HashMap;

const APP_ID: &str = "mp-terminal";

/// The letters: Geist Mono, his pick 2026-12-11 as the free stand-in for Apple's SF Mono
/// (Apple's alone; the Apple Sheet has no mono row). Variable, so one file draws every
/// weight, the desktop's Medium (583) included.
const MONO_TTF: &[u8] = include_bytes!("../assets/GeistMono.ttf");
const MONO: Font = Font::with_name("Geist Mono");
/// foot's size on this desktop (`font=monospace:size=12`: 12 pt = 16 px), what his eyes
/// are used to; Ctrl+plus / minus come in step 3.
const SIZE: f32 = 16.0;
/// Rows one line of the font apart, Terminal.app's default spacing (iced_term's own 1.3
/// spreads them).
const LINE: f32 = 1.2;

/// Programs' coloured words in Apple's system colours (his pick 2026-12-11 over
/// Terminal.app's old sixteen, made for a white page): the Apple Sheet's `Accents
/// (Opaque)` rows, light and dark, from Apple's design kit. Apple has no bright set, so
/// the bright six are the same. Red, green, yellow, blue, magenta (System Purple), cyan.
const SYSTEM_LIGHT: [&str; 6] = ["#FF3B30", "#28CD41", "#FFCC00", "#007AFF", "#AF52DE", "#55BEF0"];
const SYSTEM_DARK: [&str; 6] = ["#FF453A", "#32D74B", "#FFD60A", "#0A84FF", "#BF5AF2", "#5AC8F5"];
/// System Gray (the same rows): faint words (bright black), and white in light mode,
/// where the words' own colour is dark.
const GRAY_LIGHT: &str = "#8E8E93";
const GRAY_DARK: &str = "#98989D";
/// The Sheet's `.Black` / `.White`.
const BLACK: &str = "#000000";
const WHITE: &str = "#FFFFFF";

fn main() -> iced::Result {
    mp_ui::only_our_font();
    colours::hold();
    iced::daemon(App::new, App::update, App::view)
        .title(|a: &App, _| a.title.clone())
        .subscription(App::subscription)
        .style(|a: &App, _| iced::theme::Style { background_color: a.colours.surface, text_color: a.colours.on_surface })
        .settings(iced::Settings { fonts: vec![MONO_TTF.into()], ..Default::default() })
        .run()
}

struct App {
    colours: Colours,
    /// None until the window is open: iced loads the app's fonts as its first window
    /// opens, and the terminal measures its cell from the font when made.
    term: Option<Terminal>,
    title: String,
}

#[derive(Debug, Clone)]
enum Message {
    Opened,
    Term(Event),
    Colours,
    Closed,
}

impl App {
    fn new() -> (Self, Task<Message>) {
        let platform_specific = window::settings::PlatformSpecific { application_id: APP_ID.into(), ..Default::default() };
        let (_, open) = window::open(window::Settings { platform_specific, ..Default::default() });
        (Self { colours: colours::load(), term: None, title: "Terminal".into() }, open.map(|_| Message::Opened))
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Opened => match Terminal::new(0, self.settings()) {
                Ok(term) => {
                    let focus = TerminalView::focus(term.widget_id().clone());
                    self.term = Some(term);
                    return focus;
                }
                Err(e) => {
                    eprintln!("mp-terminal: starting the shell: {e}");
                    return iced::exit();
                }
            },
            Message::Term(Event::BackendCall(_, cmd)) => {
                if let Some(term) = &mut self.term {
                    match term.handle(Command::ProxyToBackend(cmd)) {
                        Action::Shutdown => return iced::exit(),
                        Action::ChangeTitle(title) => self.title = title,
                        Action::Ignore => {}
                    }
                }
            }
            Message::Colours => {
                self.colours = colours::load();
                if let Some(term) = &mut self.term {
                    term.handle(Command::ChangeTheme(Box::new(palette(&self.colours))));
                }
            }
            Message::Closed => return iced::exit(),
        }
        Task::none()
    }

    fn view(&self, _: window::Id) -> Element<'_, Message> {
        match &self.term {
            Some(term) => TerminalView::show(term).map(Message::Term),
            None => container("").into(),
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut all = vec![window::close_events().map(|_| Message::Closed), colours::changes().map(|()| Message::Colours)];
        if let Some(term) = &self.term {
            all.push(term.subscription().map(Message::Term));
        }
        Subscription::batch(all)
    }

    fn settings(&self) -> Settings {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
        // Programs pick their colours from these: 256 colours by name, every colour (Claude
        // Code's) by COLORTERM. alacritty's engine sets neither.
        let env = HashMap::from([("TERM".into(), "xterm-256color".into()), ("COLORTERM".into(), "truecolor".into())]);
        Settings {
            font: FontSettings { size: SIZE, scale_factor: LINE, font_type: MONO },
            theme: ThemeSettings::new(Box::new(palette(&self.colours))),
            backend: BackendSettings { program: shell, args: vec![], env, working_directory: std::env::current_dir().ok() },
        }
    }
}

/// Apple's colours for the light or dark set on now (`Colours::dark`, read, never
/// guessed), on the desktop's own window ground and words (`surface`, `on_surface`), so a
/// switch follows. Dim colours at two thirds, alacritty's own dimming.
fn palette(c: &Colours) -> ColorPalette {
    let hex = |c: iced::Color| {
        let [r, g, b, _] = c.into_rgba8();
        format!("#{r:02x}{g:02x}{b:02x}")
    };
    let dim = |h: &str| {
        let v = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).map_or(0, |v| (u16::from(v) * 2 / 3) as u8);
        format!("#{:02x}{:02x}{:02x}", v(1), v(3), v(5))
    };
    let (system, gray) = if c.dark { (SYSTEM_DARK, GRAY_DARK) } else { (SYSTEM_LIGHT, GRAY_LIGHT) };
    let words = hex(c.on_surface);
    let white = if c.dark { words.clone() } else { gray.to_string() };
    let [red, green, yellow, blue, magenta, cyan] = system.map(String::from);
    ColorPalette {
        dim_foreground: dim(&words),
        dim_black: dim(BLACK),
        dim_red: dim(&red),
        dim_green: dim(&green),
        dim_yellow: dim(&yellow),
        dim_blue: dim(&blue),
        dim_magenta: dim(&magenta),
        dim_cyan: dim(&cyan),
        dim_white: dim(&white),
        foreground: words,
        background: hex(c.surface),
        black: BLACK.into(),
        bright_black: gray.into(),
        bright_red: red.clone(),
        bright_green: green.clone(),
        bright_yellow: yellow.clone(),
        bright_blue: blue.clone(),
        bright_magenta: magenta.clone(),
        bright_cyan: cyan.clone(),
        bright_white: WHITE.into(),
        red,
        green,
        yellow,
        blue,
        magenta,
        cyan,
        white,
        bright_foreground: None,
    }
}
