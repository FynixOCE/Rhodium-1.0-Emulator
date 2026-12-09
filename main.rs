mod assembler;
mod colours;
mod cpu;
mod highlighter;
mod isa;

use cpu::Cpu;
use highlighter::AsmHighlighter;
use iced::alignment::{Horizontal, Vertical};
use iced::time::{self, Duration, Instant};
use iced::widget::{
    button, canvas, column, container, row, scrollable, text, text_editor, text_input, Container,
};
use iced::{
    color, keyboard, mouse, Background, Border, Color, Element, Font, Length, Padding, Point,
    Rectangle, Renderer, Size, Subscription, Task, Theme,
};
use isa::{DEFAULT_SCREEN_HEIGHT, DEFAULT_SCREEN_WIDTH, MAX_SCREEN_SIDE, RAM_SIZE};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

const TICK_MS: u64 = 20;
const MAX_STEPS_PER_TICK: u64 = 500;
const MAX_RATE: f64 = 25_000.0;
const LOG_LIMIT: usize = 250;
const RAM_COLUMNS: usize = 11;
const SAMPLE_PROGRAM: &str = include_str!("../programs/example.s");

const WINDOW: Color = color!(0x1B1B1B);
const PANEL: Color = color!(0x252525);
const PANEL_BORDER: Color = color!(0x4B4B4B);
const EDITOR_BG: Color = color!(0x1F1F1F);
const TEXT: Color = color!(0xE2E2E2);
const TEXT_DIM: Color = color!(0x9B9B9B);
const BUTTON: Color = color!(0x3A3A3A);
const BUTTON_HOVER: Color = color!(0x4A4A4A);
const BUTTON_PRESSED: Color = color!(0x2D2D2D);
const BUTTON_DISABLED: Color = color!(0x2A2A2A);
const ACCENT: Color = color!(0x8F8F8F);
const HIGHLIGHT: Color = color!(0x5A5A5A);
const PIXEL_ON: Color = color!(0xF0F0F0);
const PIXEL_OFF: Color = color!(0x2E2E2E);
const SCREEN_BACKGROUND: Color = color!(0x151515);
const ERROR_COLOUR: Color = color!(0xFF7B7B);

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title(App::title)
        .subscription(App::subscription)
        .theme(App::theme)
        .window_size(Size::new(1320.0, 760.0))
        .centered()
        .run()
}

#[derive(Debug, Clone)]
enum Message {
    EditorAction(text_editor::Action),
    NameChanged(String),
    NewFile,
    OpenFile,
    FileOpened(Result<Option<(PathBuf, String)>, String>),
    SaveFile,
    FileSaved(Result<Option<PathBuf>, String>),
    Start,
    Stop,
    Step,
    Reset,
    RateChanged(String),
    ScreenWidthChanged(String),
    ScreenHeightChanged(String),
    SearchChanged(String),
    Tick(Instant),
}

#[derive(Clone, Copy, PartialEq)]
enum LogKind {
    Info,
    Step,
    Error,
}

struct LogLine {
    kind: LogKind,
    text: String,
}

struct App {
    editor: text_editor::Content,
    file_name: String,
    file_path: Option<PathBuf>,
    cpu: Cpu,
    loaded: bool,
    running: bool,
    rate_text: String,
    rate: f64,
    width_text: String,
    height_text: String,
    pending_steps: f64,
    last_tick: Option<Instant>,
    log: VecDeque<LogLine>,
    search_text: String,
    theme: Theme,
}

impl App {
    fn new() -> Self {
        let mut app = App {
            editor: text_editor::Content::with_text(SAMPLE_PROGRAM),
            file_name: String::from("example.s"),
            file_path: None,
            cpu: Cpu::new(DEFAULT_SCREEN_WIDTH, DEFAULT_SCREEN_HEIGHT),
            loaded: false,
            running: false,
            rate_text: String::from("100"),
            rate: 100.0,
            width_text: DEFAULT_SCREEN_WIDTH.to_string(),
            height_text: DEFAULT_SCREEN_HEIGHT.to_string(),
            pending_steps: 0.0,
            last_tick: None,
            log: VecDeque::new(),
            search_text: String::new(),
            theme: build_theme(),
        };
        app.push_log(
            LogKind::Info,
            "Press Start or Step to assemble and run the program.",
        );
        app
    }

    fn title(&self) -> String {
        String::from("Rhodium VM")
    }

    fn theme(&self) -> Theme {
        self.theme.clone()
    }

    fn subscription(&self) -> Subscription<Message> {
        if self.running {
            time::every(Duration::from_millis(TICK_MS)).map(Message::Tick)
        } else {
            Subscription::none()
        }
    }

    fn push_log(&mut self, kind: LogKind, text: impl Into<String>) {
        if self.log.len() >= LOG_LIMIT {
            self.log.pop_front();
        }
        self.log.push_back(LogLine {
            kind,
            text: text.into(),
        });
    }

    fn reset_program(&mut self) {
        self.running = false;
        self.pending_steps = 0.0;
        self.last_tick = None;
        self.log.clear();
        match assembler::assemble(&self.editor.text()) {
            Ok(words) => {
                let count = words.len();
                self.cpu.load(words);
                self.loaded = true;
                self.push_log(
                    LogKind::Info,
                    format!("Assembled {} instructions. Ready.", count),
                );
            }
            Err(errors) => {
                self.loaded = false;
                self.cpu.load(Vec::new());
                self.push_log(
                    LogKind::Error,
                    format!("Assembly failed with {} error(s):", errors.len()),
                );
                for error in errors {
                    self.push_log(
                        LogKind::Error,
                        format!("  line {}: {}", error.line, error.message),
                    );
                }
            }
        }
    }

    fn step_once(&mut self) -> bool {
        if self.cpu.halted {
            self.running = false;
            self.push_log(
                LogKind::Info,
                "The CPU is halted. Press Reset or Start to run again.",
            );
            return false;
        }
        match self.cpu.step() {
            Ok(trace) => {
                self.push_log(LogKind::Step, trace.line());
                if self.cpu.halted {
                    self.running = false;
                    let message = format!("Halted after {} steps.", self.cpu.steps);
                    self.push_log(LogKind::Info, message);
                    return false;
                }
                true
            }
            Err(message) => {
                self.running = false;
                self.push_log(LogKind::Error, message);
                false
            }
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::EditorAction(action) => {
                let edited = matches!(action, text_editor::Action::Edit(_));
                self.editor.perform(action);
                if edited {
                    self.loaded = false;
                    self.running = false;
                }
                Task::none()
            }
            Message::NameChanged(name) => {
                self.file_name = name;
                let current = self
                    .file_path
                    .as_ref()
                    .map(|path| file_name_of(path));
                if current.as_deref() != Some(self.file_name.as_str()) {
                    self.file_path = None;
                }
                Task::none()
            }
            Message::NewFile => {
                self.editor = text_editor::Content::new();
                self.file_name = String::from("programname.s");
                self.file_path = None;
                self.loaded = false;
                self.running = false;
                Task::none()
            }
            Message::OpenFile => Task::perform(open_file(), Message::FileOpened),
            Message::FileOpened(result) => {
                match result {
                    Ok(Some((path, contents))) => {
                        self.editor = text_editor::Content::with_text(&contents);
                        self.file_name = file_name_of(&path);
                        self.loaded = false;
                        self.running = false;
                        self.log.clear();
                        let note = format!("Opened {}", path.display());
                        self.file_path = Some(path);
                        self.push_log(LogKind::Info, note);
                    }
                    Ok(None) => {}
                    Err(message) => self.push_log(LogKind::Error, message),
                }
                Task::none()
            }
            Message::SaveFile => {
                let contents = self.editor.text();
                Task::perform(
                    save_file(self.file_path.clone(), self.file_name.clone(), contents),
                    Message::FileSaved,
                )
            }
            Message::FileSaved(result) => {
                match result {
                    Ok(Some(path)) => {
                        self.file_name = file_name_of(&path);
                        let note = format!("Saved {}", path.display());
                        self.file_path = Some(path);
                        self.push_log(LogKind::Info, note);
                    }
                    Ok(None) => {}
                    Err(message) => self.push_log(LogKind::Error, message),
                }
                Task::none()
            }
            Message::Start => {
                if !self.loaded || self.cpu.halted {
                    self.reset_program();
                }
                if self.loaded && !self.cpu.halted {
                    self.running = true;
                    self.last_tick = None;
                    self.pending_steps = 0.0;
                }
                Task::none()
            }
            Message::Stop => {
                self.running = false;
                Task::none()
            }
            Message::Step => {
                self.running = false;
                if !self.loaded {
                    self.reset_program();
                }
                if self.loaded {
                    self.step_once();
                }
                Task::none()
            }
            Message::Reset => {
                self.reset_program();
                Task::none()
            }
            Message::RateChanged(value) => {
                self.rate_text = value;
                if let Ok(parsed) = self.rate_text.trim().parse::<f64>() {
                    if parsed > 0.0 {
                        self.rate = parsed.min(MAX_RATE);
                    }
                }
                Task::none()
            }
            Message::ScreenWidthChanged(value) => {
                let (cleaned, size) = clean_size(&value);
                self.width_text = cleaned;
                if let Some(width) = size {
                    self.cpu.resize_screen(width, self.cpu.screen_height);
                }
                Task::none()
            }
            Message::ScreenHeightChanged(value) => {
                let (cleaned, size) = clean_size(&value);
                self.height_text = cleaned;
                if let Some(height) = size {
                    self.cpu.resize_screen(self.cpu.screen_width, height);
                }
                Task::none()
            }
            Message::SearchChanged(value) => {
                self.search_text = value;
                Task::none()
            }
            Message::Tick(now) => {
                if !self.running {
                    return Task::none();
                }
                let elapsed = match self.last_tick {
                    Some(previous) => now.saturating_duration_since(previous).as_secs_f64(),
                    None => TICK_MS as f64 / 1000.0,
                };
                self.last_tick = Some(now);
                self.pending_steps += elapsed.min(0.25) * self.rate;
                let mut budget = self.pending_steps.floor() as u64;
                self.pending_steps -= budget as f64;
                if budget > MAX_STEPS_PER_TICK {
                    budget = MAX_STEPS_PER_TICK;
                    self.pending_steps = 0.0;
                }
                for _ in 0..budget {
                    if !self.step_once() {
                        break;
                    }
                }
                Task::none()
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let top = row![self.control_panel(), self.display_panel()]
            .spacing(8.0)
            .height(Length::FillPortion(11));
        let right = column![top, self.ram_panel().height(Length::FillPortion(9))]
            .spacing(8.0)
            .width(Length::FillPortion(7));
        let left = self.editor_panel().width(Length::FillPortion(3));
        container(row![left, right].spacing(8.0))
            .padding(Padding::new(8.0))
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn editor_panel(&self) -> Container<'_, Message> {
        let header = row![
            text_input("programname.s", &self.file_name)
                .on_input(Message::NameChanged)
                .padding(Padding::new(5.0))
                .size(14.0)
                .width(Length::Fill),
            small_button("New", Some(Message::NewFile)),
            small_button("Open", Some(Message::OpenFile)),
            small_button("Save", Some(Message::SaveFile)),
        ]
        .spacing(6.0)
        .align_y(Vertical::Center);

        let editor = text_editor(&self.editor)
            .on_action(Message::EditorAction)
            .key_binding(tab_binding)
            .highlight_with::<AsmHighlighter>((), highlighter::to_format)
            .font(Font::MONOSPACE)
            .size(14.0)
            .padding(Padding::new(8.0))
            .height(Length::Fill)
            .style(editor_style);

        panel(column![header, editor].spacing(8.0))
    }

    fn control_panel(&self) -> Container<'_, Message> {
        let status = if self.cpu.halted {
            "Halted"
        } else if self.running {
            "Running"
        } else if self.loaded {
            "Paused"
        } else {
            "Ready"
        };

        let title = column![
            text(format!("Program: {}", self.cpu.pc)).size(22.0),
            text(format!("{}  |  steps: {}", status, self.cpu.steps))
                .size(12.0)
                .color(TEXT_DIM),
        ]
        .spacing(2.0)
        .width(Length::Fill)
        .align_x(Horizontal::Center);

        let controls = row![
            small_button("Start", if self.running { None } else { Some(Message::Start) }),
            small_button("Stop", if self.running { Some(Message::Stop) } else { None }),
            small_button("Step", Some(Message::Step)),
            small_button("Reset", Some(Message::Reset)),
            text("Rate:").size(14.0),
            text_input("100", &self.rate_text)
                .on_input(Message::RateChanged)
                .padding(Padding::new(5.0))
                .size(14.0)
                .width(Length::Fixed(72.0)),
        ]
        .spacing(6.0)
        .align_y(Vertical::Center);

        let mut rows: Vec<Element<'_, Message>> = Vec::new();
        rows.push(table_row(
            String::from("Index"),
            String::from("Value"),
            TEXT_DIM,
        ));
        for index in 1..8 {
            let value = self.cpu.regs[index];
            rows.push(table_row(
                format!("Register {}", index),
                format!("{}  (0x{:02X})", value, value),
                TEXT,
            ));
        }
        let flags = self.cpu.flags;
        rows.push(table_row(
            String::from("Flags"),
            format!(
                "Z: {} | C: {} | E: {}",
                flags.zero as u8, flags.carry as u8, flags.even as u8
            ),
            TEXT,
        ));

        let table = container(column(rows).spacing(5.0).width(Length::Fill))
            .padding(Padding::new(8.0))
            .width(Length::Fill)
            .style(inset_style);

        panel(
            column![
                title,
                container(controls).center_x(Length::Fill),
                table
            ]
            .spacing(14.0),
        )
    }

    fn display_panel(&self) -> Element<'_, Message> {
        let screen = canvas(Screen {
            pixels: self.cpu.screen.clone(),
            width: self.cpu.screen_width,
            height: self.cpu.screen_height,
        })
        .width(Length::FillPortion(3))
        .height(Length::Fill);

        let number = match self.cpu.number_text() {
            Some(value) => value,
            None => String::from("--"),
        };
        let mode = if self.cpu.signed_mode {
            "signed"
        } else {
            "unsigned"
        };
        let readout = column![
            text("Number").size(12.0).color(TEXT_DIM),
            text(number).size(34.0).font(Font::MONOSPACE),
            text(mode).size(12.0).color(TEXT_DIM),
        ]
        .spacing(4.0)
        .width(Length::FillPortion(2));

        let size_header = row![
            text("Display").size(12.0).color(TEXT_DIM),
            text("X:").size(13.0),
            text_input("48", &self.width_text)
                .on_input(Message::ScreenWidthChanged)
                .padding(Padding::new(3.0))
                .size(13.0)
                .width(Length::Fixed(52.0)),
            text("Y:").size(13.0),
            text_input("24", &self.height_text)
                .on_input(Message::ScreenHeightChanged)
                .padding(Padding::new(3.0))
                .size(13.0)
                .width(Length::Fixed(52.0)),
        ]
        .spacing(8.0)
        .align_y(Vertical::Center);

        let display = panel(
            column![
                size_header,
                row![screen, readout].spacing(8.0).height(Length::Fill),
            ]
            .spacing(6.0),
        )
        .height(Length::FillPortion(5));

        let log = self.log_panel().height(Length::FillPortion(6));

        column![display, log]
            .spacing(8.0)
            .width(Length::Fill)
            .into()
    }

    fn log_panel(&self) -> Container<'_, Message> {
        let lines: Vec<Element<'_, Message>> = self
            .log
            .iter()
            .map(|line| {
                let colour = match line.kind {
                    LogKind::Info => TEXT_DIM,
                    LogKind::Step => TEXT,
                    LogKind::Error => ERROR_COLOUR,
                };
                text(line.text.clone())
                    .font(Font::MONOSPACE)
                    .size(12.0)
                    .color(colour)
                    .into()
            })
            .collect();

        panel(
            column![
                text("Execution Log").size(12.0).color(TEXT_DIM),
                scrollable(column(lines).width(Length::Fill))
                    .anchor_bottom()
                    .width(Length::Fill)
                    .height(Length::Fill),
            ]
            .spacing(6.0),
        )
    }

    fn ram_panel(&self) -> Container<'_, Message> {
        let search = parse_search(&self.search_text);
        let first = match search {
            Some(address) if address < RAM_SIZE => (address / RAM_COLUMNS) * RAM_COLUMNS,
            _ => 0,
        };

        let mut rows: Vec<Element<'_, Message>> = Vec::new();
        let mut start = first;
        while start < RAM_SIZE {
            let end = (start + RAM_COLUMNS).min(RAM_SIZE);
            let cells: Vec<Element<'_, Message>> = (start..end)
                .map(|address| self.ram_cell(address, search))
                .collect();
            rows.push(row(cells).spacing(10.0).into());
            start = end;
        }

        let header = row![
            text("RAM Viewer").size(12.0).color(TEXT_DIM),
            text("Search:").size(14.0),
            text_input("address", &self.search_text)
                .on_input(Message::SearchChanged)
                .padding(Padding::new(5.0))
                .size(14.0)
                .width(Length::Fixed(110.0)),
        ]
        .spacing(10.0)
        .align_y(Vertical::Center);

        panel(
            column![
                header,
                scrollable(column(rows).spacing(3.0).width(Length::Fill))
                    .width(Length::Fill)
                    .height(Length::Fill),
            ]
            .spacing(8.0),
        )
    }

    fn ram_cell(&self, address: usize, search: Option<usize>) -> Element<'_, Message> {
        let value = self.cpu.ram[address];
        let label = text(format!("{:>3}: {:>3}", address, value))
            .font(Font::MONOSPACE)
            .size(13.0);
        if search == Some(address) {
            container(label.color(TEXT))
                .padding(Padding::new(2.0))
                .style(highlight_style)
                .into()
        } else if self.cpu.last_write == Some(address) {
            label.color(TEXT).into()
        } else {
            label.color(TEXT_DIM).into()
        }
    }
}

fn panel<'a>(content: impl Into<Element<'a, Message>>) -> Container<'a, Message> {
    container(content)
        .padding(Padding::new(8.0))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(panel_style)
}

fn small_button(label: &'static str, message: Option<Message>) -> Element<'static, Message> {
    button(text(label).size(14.0))
        .padding(Padding {
            top: 4.0,
            right: 10.0,
            bottom: 4.0,
            left: 10.0,
        })
        .on_press_maybe(message)
        .style(gray_button)
        .into()
}

fn table_row<'a>(left: String, right: String, colour: Color) -> Element<'a, Message> {
    row![
        container(text(left).size(14.0).color(colour)).center_x(Length::Fill),
        container(text(right).size(14.0).color(colour)).center_x(Length::Fill),
    ]
    .spacing(8.0)
    .width(Length::Fill)
    .into()
}

fn tab_binding(key_press: text_editor::KeyPress) -> Option<text_editor::Binding<Message>> {
    let is_tab = matches!(
        key_press.key,
        keyboard::Key::Named(keyboard::key::Named::Tab)
    );
    let focused = matches!(key_press.status, text_editor::Status::Focused { .. });
    if is_tab && focused {
        Some(text_editor::Binding::Sequence(vec![
            text_editor::Binding::Insert(' '),
            text_editor::Binding::Insert(' '),
            text_editor::Binding::Insert(' '),
            text_editor::Binding::Insert(' '),
        ]))
    } else {
        text_editor::Binding::from_key_press(key_press)
    }
}

fn clean_size(input: &str) -> (String, Option<usize>) {
    let digits: String = input
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(3)
        .collect();
    match digits.parse::<usize>() {
        Ok(0) | Err(_) => (digits, None),
        Ok(value) if value > MAX_SCREEN_SIDE => (MAX_SCREEN_SIDE.to_string(), Some(MAX_SCREEN_SIDE)),
        Ok(value) => (digits, Some(value)),
    }
}

fn parse_search(input: &str) -> Option<usize> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        Some(hex) => usize::from_str_radix(hex, 16).ok(),
        None => trimmed.parse::<usize>().ok(),
    }
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

async fn open_file() -> Result<Option<(PathBuf, String)>, String> {
    let handle = rfd::AsyncFileDialog::new()
        .set_title("Open assembly file")
        .add_filter("Assembly", &["s", "asm", "txt"])
        .pick_file()
        .await;
    match handle {
        Some(handle) => {
            let path = handle.path().to_path_buf();
            let contents = std::fs::read_to_string(&path)
                .map_err(|error| format!("Could not read {}: {}", path.display(), error))?;
            Ok(Some((path, contents)))
        }
        None => Ok(None),
    }
}

async fn save_file(
    path: Option<PathBuf>,
    name: String,
    contents: String,
) -> Result<Option<PathBuf>, String> {
    let path = match path {
        Some(path) => path,
        None => {
            let mut dialog = rfd::AsyncFileDialog::new()
                .set_title("Save assembly file")
                .add_filter("Assembly", &["s"]);
            if !name.trim().is_empty() {
                dialog = dialog.set_file_name(name.trim());
            }
            match dialog.save_file().await {
                Some(handle) => handle.path().to_path_buf(),
                None => return Ok(None),
            }
        }
    };
    std::fs::write(&path, contents)
        .map_err(|error| format!("Could not save {}: {}", path.display(), error))?;
    Ok(Some(path))
}

fn build_theme() -> Theme {
    let mut palette = iced::theme::Palette::DARK;
    palette.background = WINDOW;
    palette.text = TEXT;
    palette.primary = ACCENT;
    palette.success = ACCENT;
    palette.warning = ACCENT;
    palette.danger = ERROR_COLOUR;
    Theme::custom(String::from("Rhodium Gray"), palette)
}

fn panel_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(PANEL)),
        border: Border {
            color: PANEL_BORDER,
            width: 1.0,
            radius: 0.0.into(),
        },
        text_color: Some(TEXT),
        ..container::Style::default()
    }
}

fn inset_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(EDITOR_BG)),
        border: Border {
            color: PANEL_BORDER,
            width: 1.0,
            radius: 0.0.into(),
        },
        text_color: Some(TEXT),
        ..container::Style::default()
    }
}

fn highlight_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(HIGHLIGHT)),
        border: Border {
            color: PANEL_BORDER,
            width: 1.0,
            radius: 2.0.into(),
        },
        text_color: Some(TEXT),
        ..container::Style::default()
    }
}

fn gray_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (background, text_color) = match status {
        button::Status::Active => (BUTTON, TEXT),
        button::Status::Hovered => (BUTTON_HOVER, TEXT),
        button::Status::Pressed => (BUTTON_PRESSED, TEXT),
        button::Status::Disabled => (BUTTON_DISABLED, TEXT_DIM),
    };
    button::Style {
        background: Some(Background::Color(background)),
        text_color,
        border: Border {
            color: PANEL_BORDER,
            width: 1.0,
            radius: 3.0.into(),
        },
        ..button::Style::default()
    }
}

fn editor_style(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    let mut style = text_editor::default(theme, status);
    style.background = Background::Color(EDITOR_BG);
    style.border = Border {
        color: PANEL_BORDER,
        width: 1.0,
        radius: 0.0.into(),
    };
    style.value = TEXT;
    style.placeholder = TEXT_DIM;
    style.selection = Color {
        a: 0.4,
        ..color!(0xA0A0A0)
    };
    style
}

struct Screen {
    pixels: Vec<bool>,
    width: usize,
    height: usize,
}

impl<Message> canvas::Program<Message> for Screen {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let width = self.width.max(1);
        let height = self.height.max(1);

        let mut cell = (bounds.width / width as f32)
            .min(bounds.height / height as f32)
            .max(0.0);
        if cell >= 1.0 {
            cell = cell.floor();
        }
        let grid = cell >= 4.0;

        let used_width = cell * width as f32;
        let used_height = cell * height as f32;
        let origin_x = ((bounds.width - used_width) / 2.0).floor().max(0.0);
        let origin_y = ((bounds.height - used_height) / 2.0).floor().max(0.0);

        let backdrop = if grid { SCREEN_BACKGROUND } else { PIXEL_OFF };
        frame.fill_rectangle(
            Point::new(origin_x, origin_y),
            Size::new(used_width, used_height),
            canvas::Fill::from(backdrop),
        );

        let size = if grid { cell - 1.0 } else { cell };
        for (index, lit) in self.pixels.iter().enumerate() {
            if !grid && !*lit {
                continue;
            }
            let x = index % width;
            let y = index / width;
            let colour = if *lit { PIXEL_ON } else { PIXEL_OFF };
            frame.fill_rectangle(
                Point::new(origin_x + x as f32 * cell, origin_y + y as f32 * cell),
                Size::new(size, size),
                canvas::Fill::from(colour),
            );
        }

        vec![frame.into_geometry()]
    }
}
