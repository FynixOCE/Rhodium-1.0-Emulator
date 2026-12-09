use crate::assembler;
use crate::colours;
use crate::isa;
use iced::advanced::text::highlighter::Format;
use iced::advanced::text::Highlighter;
use iced::{Color, Font, Theme};
use std::ops::Range;

#[derive(Clone, Copy, PartialEq)]
pub struct Highlight {
    colour: Color,
}

pub struct AsmHighlighter {
    current_line: usize,
}

impl Highlighter for AsmHighlighter {
    type Settings = ();
    type Highlight = Highlight;
    type Iterator<'a> = std::vec::IntoIter<(Range<usize>, Highlight)>;

    fn new(_settings: &Self::Settings) -> Self {
        AsmHighlighter { current_line: 0 }
    }

    fn update(&mut self, _new_settings: &Self::Settings) {
        self.current_line = 0;
    }

    fn change_line(&mut self, line: usize) {
        self.current_line = self.current_line.min(line);
    }

    fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
        self.current_line += 1;
        spans(line).into_iter()
    }

    fn current_line(&self) -> usize {
        self.current_line
    }
}

pub fn to_format(highlight: &Highlight, _theme: &Theme) -> Format<Font> {
    Format {
        color: Some(highlight.colour),
        ..Format::default()
    }
}

fn colour(hex: u32) -> Color {
    Color::from_rgb8(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

fn instruction_colour(name: &str) -> u32 {
    let wanted = if name.eq_ignore_ascii_case("JMP") {
        "JID"
    } else {
        name
    };
    colours::INSTRUCTION_COLOURS
        .iter()
        .find(|(listed, _)| listed.eq_ignore_ascii_case(wanted))
        .map(|(_, hex)| *hex)
        .unwrap_or(colours::INSTRUCTION_DEFAULT)
}

fn operand_colour(token: &str) -> Option<u32> {
    if token.starts_with('$') {
        Some(colours::REGISTER)
    } else if token.starts_with('%') {
        Some(colours::PORT)
    } else if token.starts_with('.') {
        Some(colours::LABEL)
    } else if assembler::parse_number(token).is_some() {
        Some(colours::NUMBER)
    } else {
        None
    }
}

fn split_tokens(code: &str) -> Vec<(usize, &str)> {
    let mut tokens: Vec<(usize, &str)> = Vec::new();
    let mut start: Option<usize> = None;
    for (index, ch) in code.char_indices() {
        let separator = assembler::is_separator(ch);
        match (separator, start) {
            (false, None) => start = Some(index),
            (true, Some(begin)) => {
                tokens.push((begin, &code[begin..index]));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(begin) = start {
        tokens.push((begin, &code[begin..]));
    }
    tokens
}

fn spans(line: &str) -> Vec<(Range<usize>, Highlight)> {
    let mut found: Vec<(Range<usize>, Highlight)> = Vec::new();
    let code_end = assembler::comment_start(line);
    let tokens = split_tokens(&line[..code_end]);

    let is_define = tokens
        .first()
        .map_or(false, |(_, first)| first.eq_ignore_ascii_case("define"));
    let instruction_index = match tokens.first() {
        Some((_, first)) if first.starts_with('.') => 1,
        _ => 0,
    };
    let mut mnemonic: Option<&'static str> = None;

    for (position, (begin, token)) in tokens.iter().enumerate() {
        let hex = if is_define {
            match position {
                0 => Some(colours::DEFINE),
                1 => None,
                _ => operand_colour(token),
            }
        } else if position < instruction_index {
            Some(colours::LABEL)
        } else if position == instruction_index {
            match isa::find_op(token) {
                Some(info) => {
                    mnemonic = Some(info.name);
                    Some(instruction_colour(token))
                }
                None => Some(colours::UNKNOWN),
            }
        } else if mnemonic == Some("BRC") && position == instruction_index + 1 {
            if isa::CONDITIONS
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case(token))
            {
                Some(colours::CONDITION)
            } else {
                None
            }
        } else {
            operand_colour(token)
        };

        if let Some(hex) = hex {
            let start = *begin;
            found.push((
                start..start + token.len(),
                Highlight { colour: colour(hex) },
            ));
        }
    }

    if code_end < line.len() {
        found.push((
            code_end..line.len(),
            Highlight {
                colour: colour(colours::COMMENT),
            },
        ));
    }

    found
}
