//! M&P Terminal (M&P Terminal plan, step 1): one window with one tab running his login
//! shell, drawn by iced_term (alacritty's terminal engine in an iced widget, our copy in
//! `patches/iced_term`) in Zed's terminal look with the desktop's own colours (his pick
//! 2026-12-11: "i want to copy zed's look exactly", "for colors i want to use our own").

use iced::widget::container;
use iced::{Color, Element, Fill, Font, Subscription, Task, window};
use iced_term::actions::Action;
use iced_term::settings::{BackendSettings, FontSettings, Settings, ThemeSettings};
use iced_term::{ColorPalette, Command, Event, Terminal, TerminalView};
use mp_ui::colours::{self, Colours};
use mp_ui::see;
use std::collections::HashMap;

const APP_ID: &str = "mp-terminal";

/// The letters: Lilex, the font Zed's terminal draws (`.ZedMono`), Zed's own four faces
/// (`assets/README.md`), at Zed's 400 and 700.
const FACES: [&[u8]; 4] = [include_bytes!("../assets/Lilex-Regular.ttf"), include_bytes!("../assets/Lilex-Bold.ttf"), include_bytes!("../assets/Lilex-Italic.ttf"), include_bytes!("../assets/Lilex-BoldItalic.ttf")];
const MONO: Font = Font::with_name("Lilex");
/// Zed 1.32.0's terminal, `assets/settings/default.json`: its size is the editor's
/// (`buffer_font_size` 15) and its line `"standard"`, 1.3 (Zed rounds the line to whole
/// pixels, as our iced_term copy does: 20). Ctrl+plus / minus come in step 3.
const SIZE: f32 = 15.0;
const LINE: f32 = 1.3;

fn main() -> iced::Result {
    mp_ui::only_our_font();
    colours::hold();
    iced::daemon(App::new, App::update, App::view)
        .title(|a: &App, _| a.title.clone())
        .subscription(App::subscription)
        // The ground is the terminal's own (`ground`), so the window adds none.
        .style(|a: &App, _| iced::theme::Style { background_color: Color::TRANSPARENT, text_color: a.colours.on_surface })
        .settings(iced::Settings { fonts: FACES.map(Into::into).to_vec(), ..Default::default() })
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
        // See-through (`transparent`): only the ground fades, as foot's (`ground`).
        let (_, open) = window::open(window::Settings { transparent: true, platform_specific, ..Default::default() });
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
            None => container("").width(Fill).height(Fill).style(|_| container::background(ground(&self.colours))).into(),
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

/// The terminals' ground as foot has it: `surface_container`, as solid as Settings'
/// Terminal slider says (`see::terminal_solid`, foot.ini's `alpha`), read at each tap.
fn ground(c: &Colours) -> Color {
    c.surface_container.scale_alpha(f32::from(see::terminal_solid()) / 100.0)
}

/// The desktop's terminal colours for the set on now, the very ones mp-theme gives foot
/// (foot.ini): the ground (see-through only where a cell has it: foot's `alpha-mode =
/// matching`), the words `on_surface`, the sixteen `Colours::terminal`, picked words on
/// `secondary_container`. Dim colours as Zed draws dim words: at 0.7 over the ground.
fn palette(c: &Colours) -> ColorPalette {
    let hex = |c: Color| {
        let [r, g, b, a] = c.into_rgba8();
        if a == 255 { format!("#{r:02x}{g:02x}{b:02x}") } else { format!("#{r:02x}{g:02x}{b:02x}{a:02x}") }
    };
    let solid = c.surface_container;
    let dim = |ink: Color| hex(Color { a: 1.0, ..mp_ui::paint::mix(solid, ink, 0.7) });
    let [black, red, green, yellow, blue, magenta, cyan, white, bright_black, bright_red, bright_green, bright_yellow, bright_blue, bright_magenta, bright_cyan, bright_white] = c.terminal;
    ColorPalette {
        foreground: hex(c.on_surface),
        background: hex(ground(c)),
        dim_foreground: dim(c.on_surface),
        dim_black: dim(black),
        dim_red: dim(red),
        dim_green: dim(green),
        dim_yellow: dim(yellow),
        dim_blue: dim(blue),
        dim_magenta: dim(magenta),
        dim_cyan: dim(cyan),
        dim_white: dim(white),
        black: hex(black),
        red: hex(red),
        green: hex(green),
        yellow: hex(yellow),
        blue: hex(blue),
        magenta: hex(magenta),
        cyan: hex(cyan),
        white: hex(white),
        bright_black: hex(bright_black),
        bright_red: hex(bright_red),
        bright_green: hex(bright_green),
        bright_yellow: hex(bright_yellow),
        bright_blue: hex(bright_blue),
        bright_magenta: hex(bright_magenta),
        bright_cyan: hex(bright_cyan),
        bright_white: hex(bright_white),
        bright_foreground: None,
        selection: hex(c.secondary_container),
    }
}
