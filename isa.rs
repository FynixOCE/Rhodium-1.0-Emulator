pub const PROGRAM_SIZE: usize = 2048;
pub const RAM_SIZE: usize = 256;
pub const RAM_PAGE_SIZE: usize = 64;
pub const BRANCH_PAGE_SIZE: u16 = 64;
pub const STACK_DEPTH: usize = 16;
pub const DEFAULT_SCREEN_WIDTH: usize = 48;
pub const DEFAULT_SCREEN_HEIGHT: usize = 24;
pub const MAX_SCREEN_SIDE: usize = 256;

pub mod op {
    pub const NOP: u8 = 0;
    pub const HLT: u8 = 1;
    pub const JID: u8 = 2;
    pub const CAL: u8 = 3;
    pub const RET: u8 = 4;
    pub const BRC: u8 = 5;
    pub const MLD: u8 = 6;
    pub const MST: u8 = 7;
    pub const PST: u8 = 8;
    pub const PLD: u8 = 9;
    pub const LDI: u8 = 10;
    pub const MOV: u8 = 11;
    pub const INC: u8 = 12;
    pub const DEC: u8 = 13;
    pub const NEG: u8 = 14;
    pub const ADD: u8 = 15;
    pub const ADC: u8 = 16;
    pub const ADI: u8 = 17;
    pub const SUB: u8 = 18;
    pub const SBI: u8 = 19;
    pub const AND: u8 = 20;
    pub const OR: u8 = 21;
    pub const XOR: u8 = 22;
    pub const RSH: u8 = 23;
    pub const LSH: u8 = 24;
    pub const CMP: u8 = 25;
    pub const CMI: u8 = 26;
}

pub mod ports {
    pub const PIXEL_X: u8 = 0;
    pub const PIXEL_Y: u8 = 1;
    pub const DRAW_PIXEL: u8 = 2;
    pub const CLEAR_PIXEL: u8 = 3;
    pub const LOAD_PIXEL: u8 = 4;
    pub const BUFFER_SCREEN: u8 = 5;
    pub const CLEAR_BUFFER: u8 = 6;
    pub const SHOW_NUMBER: u8 = 7;
    pub const CLEAR_NUMBER: u8 = 8;
    pub const SIGNED_MODE: u8 = 9;
    pub const UNSIGNED_MODE: u8 = 10;
    pub const RNG: u8 = 11;
    pub const RAM_PAGE: u8 = 12;
}

pub const PORTS: &[(&str, u8)] = &[
    ("PIXEL_X", ports::PIXEL_X),
    ("PIXEL_Y", ports::PIXEL_Y),
    ("DRAW_PIXEL", ports::DRAW_PIXEL),
    ("CLEAR_PIXEL", ports::CLEAR_PIXEL),
    ("LOAD_PIXEL", ports::LOAD_PIXEL),
    ("BUFFER_SCREEN", ports::BUFFER_SCREEN),
    ("CLEAR_BUFFER", ports::CLEAR_BUFFER),
    ("SHOW_NUMBER", ports::SHOW_NUMBER),
    ("CLEAR_NUMBER", ports::CLEAR_NUMBER),
    ("SIGNED_MODE", ports::SIGNED_MODE),
    ("UNSIGNED_MODE", ports::UNSIGNED_MODE),
    ("RNG", ports::RNG),
    ("RAM_PAGE", ports::RAM_PAGE),
];

pub const CONDITIONS: &[(&str, u8)] = &[
    ("Z", 0),
    ("EQ", 0),
    ("NZ", 1),
    ("NE", 1),
    ("C", 2),
    ("GE", 2),
    ("CS", 2),
    ("NC", 3),
    ("LT", 3),
    ("CC", 3),
    ("E", 4),
    ("EVEN", 4),
    ("O", 5),
    ("ODD", 5),
    ("GT", 6),
    ("LE", 7),
];

pub const CONDITION_NAMES: [&str; 8] = ["Z", "NZ", "C", "NC", "E", "O", "GT", "LE"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    None,
    Address,
    Branch,
    RegOffset,
    RegPort,
    RegImm,
    ThreeReg,
    TwoReg,
    Shift,
    Compare,
}

pub struct OpInfo {
    pub id: u8,
    pub name: &'static str,
    pub layout: Layout,
}

pub static OPS: [OpInfo; 27] = [
    OpInfo { id: op::NOP, name: "NOP", layout: Layout::None },
    OpInfo { id: op::HLT, name: "HLT", layout: Layout::None },
    OpInfo { id: op::JID, name: "JID", layout: Layout::Address },
    OpInfo { id: op::CAL, name: "CAL", layout: Layout::Address },
    OpInfo { id: op::RET, name: "RET", layout: Layout::None },
    OpInfo { id: op::BRC, name: "BRC", layout: Layout::Branch },
    OpInfo { id: op::MLD, name: "MLD", layout: Layout::RegOffset },
    OpInfo { id: op::MST, name: "MST", layout: Layout::RegOffset },
    OpInfo { id: op::PST, name: "PST", layout: Layout::RegPort },
    OpInfo { id: op::PLD, name: "PLD", layout: Layout::RegPort },
    OpInfo { id: op::LDI, name: "LDI", layout: Layout::RegImm },
    OpInfo { id: op::MOV, name: "MOV", layout: Layout::TwoReg },
    OpInfo { id: op::INC, name: "INC", layout: Layout::TwoReg },
    OpInfo { id: op::DEC, name: "DEC", layout: Layout::TwoReg },
    OpInfo { id: op::NEG, name: "NEG", layout: Layout::TwoReg },
    OpInfo { id: op::ADD, name: "ADD", layout: Layout::ThreeReg },
    OpInfo { id: op::ADC, name: "ADC", layout: Layout::ThreeReg },
    OpInfo { id: op::ADI, name: "ADI", layout: Layout::RegImm },
    OpInfo { id: op::SUB, name: "SUB", layout: Layout::ThreeReg },
    OpInfo { id: op::SBI, name: "SBI", layout: Layout::RegImm },
    OpInfo { id: op::AND, name: "AND", layout: Layout::ThreeReg },
    OpInfo { id: op::OR, name: "OR", layout: Layout::ThreeReg },
    OpInfo { id: op::XOR, name: "XOR", layout: Layout::ThreeReg },
    OpInfo { id: op::RSH, name: "RSH", layout: Layout::Shift },
    OpInfo { id: op::LSH, name: "LSH", layout: Layout::Shift },
    OpInfo { id: op::CMP, name: "CMP", layout: Layout::Compare },
    OpInfo { id: op::CMI, name: "CMI", layout: Layout::RegImm },
];

pub fn find_op(name: &str) -> Option<&'static OpInfo> {
    let upper = name.to_ascii_uppercase();
    let wanted = if upper == "JMP" { String::from("JID") } else { upper };
    OPS.iter().find(|info| info.name == wanted)
}

pub fn condition_name(code: u8) -> &'static str {
    CONDITION_NAMES[(code & 7) as usize]
}

pub fn port_name(port: u8) -> &'static str {
    PORTS
        .iter()
        .find(|(_, number)| *number == port)
        .map(|(name, _)| *name)
        .unwrap_or("UNUSED")
}

pub fn port_label(port: u8) -> String {
    format!("%{} {}", port, port_name(port))
}

pub fn disassemble(word: u16, address: u16) -> String {
    let opcode = (word >> 11) as usize;
    let info = match OPS.get(opcode) {
        Some(info) => info,
        None => return format!("??? 0x{:04X}", word),
    };
    let d = (word >> 8) & 7;
    let a = (word >> 5) & 7;
    let b = (word >> 2) & 7;
    let immediate = word & 0xFF;
    let name = info.name;
    match info.layout {
        Layout::None => name.to_string(),
        Layout::Address => format!("{} {}", name, word & 0x7FF),
        Layout::Branch => {
            let destination = (address & !(BRANCH_PAGE_SIZE - 1)) | (word & 0x3F);
            format!("{} {}, {}", name, condition_name(d as u8), destination)
        }
        Layout::RegOffset => format!("{} ${}, {}", name, d, word & 0x3F),
        Layout::RegPort => format!("{} ${}, %{}", name, d, word & 0xF),
        Layout::RegImm => format!("{} ${}, {}", name, d, immediate),
        Layout::ThreeReg => format!("{} ${}, ${}, ${}", name, d, a, b),
        Layout::TwoReg => format!("{} ${}, ${}", name, d, a),
        Layout::Shift => format!("{} ${}, ${}, {}", name, d, a, word & 0x1F),
        Layout::Compare => format!("{} ${}, ${}", name, a, b),
    }
}
