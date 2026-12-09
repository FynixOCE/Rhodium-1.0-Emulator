// ============================================================================
//  COLOUR CODING FOR THE CODE EDITOR
// ============================================================================
//
//  This is the only file you need to touch to change how your assembly code
//  is coloured. Every colour is written as a hex number in the form
//  0xRRGGBB (red, green, blue), for example:
//
//      0xFF9F1C   orange
//      0xB388FF   purple
//      0x22D3EE   cyan
//      0xFFFFFF   white
//      0x000000   black
//
//  Tip: search "colour picker" online, pick a colour, copy its hex code
//  (like #FF9F1C) and type it here as 0xFF9F1C instead (swap the # for 0x).
//
//  After you change anything in this file, save it and run the program again
//  with `cargo run`. The colours are built into the program, so it has to be
//  rebuilt (cargo does that automatically).
//
// ----------------------------------------------------------------------------
//  HOW TO COLOUR AN INSTRUCTION
// ----------------------------------------------------------------------------
//
//  Look at the INSTRUCTION_COLOURS list below. Each instruction has one line:
//
//      ("ADD", 0xFF9F1C),
//
//  The first part in quotes is the instruction name. It does not matter
//  whether you write it as "ADD", "add" or "Add".
//  The second part is the colour.
//  Do not forget the comma at the end of every line.
//
//  To ADD a new instruction colour, copy any line and change it. For example,
//  to make CMP pink:
//
//      ("CMP", 0xFF8FD8),
//
//  To CHANGE a colour, just replace the hex number on that line.
//
//  To REMOVE a colour, delete the line (or put // at the start of it).
//  Instructions that are not in the list use INSTRUCTION_DEFAULT.
//
//  JMP is accepted as another name for JID. If you only list JID, then JMP
//  gets the same colour automatically.
//
// ============================================================================

pub const INSTRUCTION_COLOURS: &[(&str, u32)] = &[
    // The three colours you asked for.
    ("ADD", 0xFF9F1C), // orange
    ("PST", 0xB388FF), // purple
    ("MST", 0x22D3EE), // cyan

    // Load and move.
    ("LDI", 0x7EE787),
    ("MOV", 0x7EE787),
    ("MLD", 0x5AA9FF),
    ("PLD", 0xFF8FD8),

    // Arithmatics
    ("ADC", 0xFFC266),
    ("ADI", 0xFFC266),
    ("SUB", 0xFF7A66),
    ("SBI", 0xFF7A66),
    ("INC", 0xA3E635),
    ("DEC", 0xA3E635),
    ("NEG", 0xA3E635),
    ("AND", 0x6EE7C8),
    ("OR", 0x6EE7C8),
    ("XOR", 0x6EE7C8),
    ("RSH", 0x9AA8FF),
    ("LSH", 0x9AA8FF),

    // Jumps, calls and branches.
    ("JID", 0xF5D76E),
    ("CAL", 0xF5D76E),
    ("RET", 0xF5D76E),
    ("BRC", 0xF5D76E),

    // Stopping and doing nothing.
    ("HLT", 0xFF5C5C),
    ("NOP", 0x7A7A7A),

    // CMP and CMI are left out on purpose. They show how an instruction that
    // is not in the list falls back to INSTRUCTION_DEFAULT below.
];

// ----------------------------------------------------------------------------
//  COLOURS FOR EVERYTHING ELSE
// ----------------------------------------------------------------------------
//  Change any of these the same way: replace the hex number.

// Instructions that are not listed in INSTRUCTION_COLOURS above.
pub const INSTRUCTION_DEFAULT: u32 = 0xF0F0F0;

// Something typed where an instruction should be, but it is not a real
// instruction (a typo, for example).
pub const UNKNOWN: u32 = 0xFF6B6B;

// Registers, like $1 or $7.
pub const REGISTER: u32 = 0xD7BA7D;

// Ports, like %0 or %pixel_x.
pub const PORT: u32 = 0xA9B665;

// Numbers, like 5, 0xFF or 0b101.
pub const NUMBER: u32 = 0xB5CEA8;

// Labels, like .loop (both where they are made and where they are used).
pub const LABEL: u32 = 0xFFFFFF;

// Conditions after BRC, like z, nz, c or gt.
pub const CONDITION: u32 = 0xF5D76E;

// The word "define" at the start of a define line.
pub const DEFINE: u32 = 0xB0B0B0;

// Comments (everything after a / or ; or #).
pub const COMMENT: u32 = 0x6B6B6B;
