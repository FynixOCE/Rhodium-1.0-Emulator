use crate::isa::{self, Layout, OpInfo, BRANCH_PAGE_SIZE, PROGRAM_SIZE};
use std::collections::HashMap;

pub struct AsmError {
    pub line: usize,
    pub message: String,
}

struct Pending {
    line: usize,
    info: &'static OpInfo,
    operands: Vec<String>,
}

fn error(line: usize, message: impl Into<String>) -> AsmError {
    AsmError {
        line,
        message: message.into(),
    }
}

pub fn comment_start(line: &str) -> usize {
    line.find(|c: char| c == '/' || c == ';' || c == '#')
        .unwrap_or(line.len())
}

pub fn is_separator(c: char) -> bool {
    c.is_whitespace() || c == ','
}

pub fn parse_number(token: &str) -> Option<i64> {
    let (negative, body) = match token.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, token),
    };
    let value = if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        i64::from_str_radix(hex, 16).ok()?
    } else if let Some(bin) = body.strip_prefix("0b").or_else(|| body.strip_prefix("0B")) {
        i64::from_str_radix(bin, 2).ok()?
    } else {
        body.parse::<i64>().ok()?
    };
    Some(if negative { -value } else { value })
}

fn tokenize(raw: &str) -> Vec<String> {
    let code = &raw[..comment_start(raw)];
    code.split(is_separator)
        .filter(|token| !token.is_empty())
        .map(|token| token.to_string())
        .collect()
}

fn substitute(token: &str, defines: &HashMap<String, String>) -> String {
    match defines.get(&token.to_ascii_uppercase()) {
        Some(value) => value.clone(),
        None => token.to_string(),
    }
}

fn label_key(token: &str) -> String {
    token
        .trim_start_matches('.')
        .trim_end_matches(':')
        .to_ascii_lowercase()
}

pub fn assemble(source: &str) -> Result<Vec<u16>, Vec<AsmError>> {
    let mut errors: Vec<AsmError> = Vec::new();
    let mut defines: HashMap<String, String> = HashMap::new();
    let mut labels: HashMap<String, usize> = HashMap::new();
    let mut pending: Vec<Pending> = Vec::new();

    for (index, raw) in source.lines().enumerate() {
        let line_number = index + 1;
        let mut tokens = tokenize(raw);
        if tokens.is_empty() {
            continue;
        }

        if tokens[0].eq_ignore_ascii_case("define") {
            if tokens.len() == 3 {
                let name = tokens[1].to_ascii_uppercase();
                let value = substitute(&tokens[2], &defines);
                defines.insert(name, value);
            } else {
                errors.push(error(
                    line_number,
                    "define needs a name and a value, like: define PIXEL_X %0",
                ));
            }
            continue;
        }

        if tokens[0].starts_with('.') {
            let name = label_key(&tokens[0]);
            if name.is_empty() {
                errors.push(error(line_number, "a label needs a name after the dot"));
            } else if labels.contains_key(&name) {
                errors.push(error(
                    line_number,
                    format!("label '{}' is already defined", tokens[0]),
                ));
            } else {
                labels.insert(name, pending.len());
            }
            tokens.remove(0);
            if tokens.is_empty() {
                continue;
            }
        }

        let mnemonic = tokens[0].clone();
        let info = match isa::find_op(&mnemonic) {
            Some(info) => info,
            None => {
                errors.push(error(
                    line_number,
                    format!("unknown instruction '{}'", mnemonic),
                ));
                continue;
            }
        };
        let operands: Vec<String> = tokens[1..]
            .iter()
            .map(|token| substitute(token, &defines))
            .collect();
        pending.push(Pending {
            line: line_number,
            info,
            operands,
        });
    }

    if pending.is_empty() && errors.is_empty() {
        errors.push(error(1, "the program has no instructions"));
    }

    if pending.len() > PROGRAM_SIZE {
        errors.push(error(
            pending[PROGRAM_SIZE].line,
            format!(
                "the program is longer than {} instructions, which is all the program memory holds",
                PROGRAM_SIZE
            ),
        ));
    }

    let mut words: Vec<u16> = Vec::with_capacity(pending.len());
    for (address, item) in pending.iter().enumerate() {
        match encode(item, address, &labels) {
            Ok(word) => words.push(word),
            Err(message) => errors.push(error(item.line, message)),
        }
    }

    if errors.is_empty() {
        Ok(words)
    } else {
        errors.sort_by_key(|e| e.line);
        Err(errors)
    }
}

fn usage(info: &OpInfo) -> String {
    let name = info.name.to_ascii_lowercase();
    match info.layout {
        Layout::None => name,
        Layout::Address => format!("{} .label", name),
        Layout::Branch => format!("{} condition, .label", name),
        Layout::RegOffset => format!("{} $reg, offset", name),
        Layout::RegPort => format!("{} $reg, %port", name),
        Layout::RegImm => format!("{} $reg, value", name),
        Layout::ThreeReg => format!("{} $dest, $a, $b", name),
        Layout::TwoReg => format!("{} $dest, $a", name),
        Layout::Shift => format!("{} $dest, $a, amount (amount is optional)", name),
        Layout::Compare => format!("{} $a, $b", name),
    }
}

fn parse_register(token: &str) -> Result<u16, String> {
    let digits = token
        .strip_prefix('$')
        .ok_or_else(|| format!("expected a register like $1, found '{}'", token))?;
    match digits.parse::<u16>() {
        Ok(number) if number <= 7 => Ok(number),
        _ => Err(format!("'{}' is not a register, use $0 to $7", token)),
    }
}

fn parse_port(token: &str) -> Result<u16, String> {
    let body = token
        .strip_prefix('%')
        .ok_or_else(|| format!("expected a port like %0 or %pixel_x, found '{}'", token))?;
    if let Some(number) = parse_number(body) {
        if (0..=15).contains(&number) {
            return Ok(number as u16);
        }
        return Err(format!("port {} is out of range, ports are %0 to %15", number));
    }
    match isa::PORTS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(body))
    {
        Some((_, number)) => Ok(*number as u16),
        None => Err(format!("unknown port '{}'", token)),
    }
}

fn parse_value(token: &str) -> Result<i64, String> {
    parse_number(token).ok_or_else(|| format!("expected a number, found '{}'", token))
}

fn parse_immediate(token: &str) -> Result<u16, String> {
    let value = parse_value(token)?;
    if (-128..=255).contains(&value) {
        Ok((value & 0xFF) as u16)
    } else {
        Err(format!(
            "{} does not fit in 8 bits (allowed: -128 to 255)",
            value
        ))
    }
}

fn parse_offset(token: &str) -> Result<u16, String> {
    let value = parse_value(token)?;
    if (0..=63).contains(&value) {
        Ok(value as u16)
    } else {
        Err(format!("offset {} is out of range (allowed: 0 to 63)", value))
    }
}

fn parse_shift(token: &str) -> Result<u16, String> {
    let value = parse_value(token)?;
    if (0..=7).contains(&value) {
        Ok(value as u16)
    } else {
        Err(format!(
            "shift amount {} is out of range (allowed: 0 to 7)",
            value
        ))
    }
}

fn parse_condition(token: &str) -> Result<u16, String> {
    isa::CONDITIONS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(token))
        .map(|(_, code)| *code as u16)
        .ok_or_else(|| {
            format!(
                "unknown condition '{}', use one of: z nz c nc e o gt le",
                token
            )
        })
}

fn parse_address(token: &str, labels: &HashMap<String, usize>) -> Result<u16, String> {
    if token.starts_with('.') {
        return match labels.get(&label_key(token)) {
            Some(address) if *address < PROGRAM_SIZE => Ok(*address as u16),
            Some(_) => Err(format!(
                "label '{}' points past the end of program memory",
                token
            )),
            None => Err(format!("unknown label '{}'", token)),
        };
    }
    let value = parse_value(token)?;
    if (0..PROGRAM_SIZE as i64).contains(&value) {
        Ok(value as u16)
    } else {
        Err(format!(
            "address {} is out of range (allowed: 0 to {})",
            value,
            PROGRAM_SIZE - 1
        ))
    }
}

fn parse_branch_target(
    token: &str,
    address: usize,
    labels: &HashMap<String, usize>,
) -> Result<u16, String> {
    let page = BRANCH_PAGE_SIZE as usize;
    if token.starts_with('.') {
        let target = parse_address(token, labels)? as usize;
        if target / page != address / page {
            return Err(format!(
                "'{}' is on page {} but this BRC is on page {}. BRC can only reach its own page of {} instructions, use JID to go further",
                token,
                target / page,
                address / page,
                page
            ));
        }
        return Ok((target % page) as u16);
    }
    let value = parse_value(token)?;
    if (0..BRANCH_PAGE_SIZE as i64).contains(&value) {
        Ok(value as u16)
    } else {
        Err(format!(
            "page address {} is out of range (allowed: 0 to {})",
            value,
            page - 1
        ))
    }
}

fn encode(
    item: &Pending,
    address: usize,
    labels: &HashMap<String, usize>,
) -> Result<u16, String> {
    let info = item.info;
    let ops = &item.operands;

    let (min, max) = match info.layout {
        Layout::None => (0, 0),
        Layout::Address => (1, 1),
        Layout::Branch
        | Layout::RegOffset
        | Layout::RegPort
        | Layout::RegImm
        | Layout::TwoReg
        | Layout::Compare => (2, 2),
        Layout::ThreeReg => (3, 3),
        Layout::Shift => (2, 3),
    };
    if ops.len() < min || ops.len() > max {
        return Err(format!(
            "{} has the wrong number of operands. Usage: {}",
            info.name,
            usage(info)
        ));
    }

    let base = (info.id as u16) << 11;
    let word = match info.layout {
        Layout::None => base,
        Layout::Address => base | parse_address(&ops[0], labels)?,
        Layout::Branch => {
            base | (parse_condition(&ops[0])? << 8)
                | parse_branch_target(&ops[1], address, labels)?
        }
        Layout::RegOffset => base | (parse_register(&ops[0])? << 8) | parse_offset(&ops[1])?,
        Layout::RegPort => base | (parse_register(&ops[0])? << 8) | parse_port(&ops[1])?,
        Layout::RegImm => base | (parse_register(&ops[0])? << 8) | parse_immediate(&ops[1])?,
        Layout::ThreeReg => {
            base | (parse_register(&ops[0])? << 8)
                | (parse_register(&ops[1])? << 5)
                | (parse_register(&ops[2])? << 2)
        }
        Layout::TwoReg => base | (parse_register(&ops[0])? << 8) | (parse_register(&ops[1])? << 5),
        Layout::Shift => {
            let amount = if ops.len() == 3 {
                parse_shift(&ops[2])?
            } else {
                1
            };
            base | (parse_register(&ops[0])? << 8) | (parse_register(&ops[1])? << 5) | amount
        }
        Layout::Compare => base | (parse_register(&ops[0])? << 5) | (parse_register(&ops[1])? << 2),
    };
    Ok(word)
}
