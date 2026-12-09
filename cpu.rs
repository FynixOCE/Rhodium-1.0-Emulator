use crate::isa::{self, op, ports, RAM_PAGE_SIZE, RAM_SIZE, STACK_DEPTH};

const RNG_SEED: u32 = 0x2545_F491;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Flags {
    pub zero: bool,
    pub carry: bool,
    pub even: bool,
}

impl Flags {
    pub fn text(&self) -> String {
        format!(
            "Z:{} C:{} E:{}",
            self.zero as u8, self.carry as u8, self.even as u8
        )
    }
}

pub struct Trace {
    pub address: u16,
    pub text: String,
    pub output: String,
}

impl Trace {
    pub fn line(&self) -> String {
        format!("{:04}: {:<22} | {}", self.address, self.text, self.output)
    }
}

pub struct Cpu {
    pub regs: [u8; 8],
    pub pc: u16,
    pub flags: Flags,
    pub ram: [u8; RAM_SIZE],
    pub halted: bool,
    pub steps: u64,
    pub screen: Vec<bool>,
    pub screen_width: usize,
    pub screen_height: usize,
    pub number: Option<u8>,
    pub signed_mode: bool,
    pub last_write: Option<usize>,
    rom: Vec<u16>,
    stack: Vec<u16>,
    buffer: Vec<bool>,
    pixel_x: u8,
    pixel_y: u8,
    ram_page: u8,
    rng: u32,
}

impl Cpu {
    pub fn new(screen_width: usize, screen_height: usize) -> Self {
        Cpu {
            regs: [0; 8],
            pc: 0,
            flags: Flags::default(),
            ram: [0; RAM_SIZE],
            halted: false,
            steps: 0,
            screen: vec![false; screen_width * screen_height],
            screen_width,
            screen_height,
            number: None,
            signed_mode: false,
            last_write: None,
            rom: Vec::new(),
            stack: Vec::new(),
            buffer: vec![false; screen_width * screen_height],
            pixel_x: 0,
            pixel_y: 0,
            ram_page: 0,
            rng: RNG_SEED,
        }
    }

    pub fn load(&mut self, words: Vec<u16>) {
        *self = Cpu::new(self.screen_width, self.screen_height);
        self.rom = words;
    }

    pub fn resize_screen(&mut self, width: usize, height: usize) {
        self.screen_width = width;
        self.screen_height = height;
        self.screen = vec![false; width * height];
        self.buffer = vec![false; width * height];
    }

    pub fn number_text(&self) -> Option<String> {
        self.number.map(|value| {
            if self.signed_mode {
                (value as i8).to_string()
            } else {
                value.to_string()
            }
        })
    }

    pub fn step(&mut self) -> Result<Trace, String> {
        if self.halted {
            return Err(String::from(
                "The CPU is halted. Press Reset to run the program again.",
            ));
        }

        let address = self.pc;
        let word = match self.rom.get(address as usize) {
            Some(word) => *word,
            None => {
                self.halted = true;
                return Err(format!(
                    "Program counter {} is past the last instruction. Add an HLT at the end of the program.",
                    address
                ));
            }
        };

        let opcode = (word >> 11) as u8;
        if opcode as usize >= isa::OPS.len() {
            self.halted = true;
            return Err(format!("Illegal opcode {} at address {}.", opcode, address));
        }

        let d = ((word >> 8) & 7) as usize;
        let a = ((word >> 5) & 7) as usize;
        let b = ((word >> 2) & 7) as usize;
        let immediate = (word & 0xFF) as u8;
        let target = word & 0x7FF;
        let offset = (word & 0x3F) as usize;
        let port_number = (word & 0xF) as u8;
        let amount = (word & 0x1F) as u32;

        let mut next = (address + 1) & 0x7FF;
        let mut output = String::from("-");

        match opcode {
            op::NOP => {}
            op::HLT => {
                self.halted = true;
                output = String::from("halted");
            }
            op::JID => {
                next = target;
                output = format!("PC = {}", target);
            }
            op::CAL => {
                if self.stack.len() >= STACK_DEPTH {
                    self.halted = true;
                    return Err(format!(
                        "Call stack overflow at address {} (the limit is {} nested calls).",
                        address, STACK_DEPTH
                    ));
                }
                self.stack.push(next);
                output = format!("call {}, return to {}", target, next);
                next = target;
            }
            op::RET => match self.stack.pop() {
                Some(return_address) => {
                    next = return_address;
                    output = format!("return to {}", return_address);
                }
                None => {
                    self.halted = true;
                    return Err(format!(
                        "RET with an empty call stack at address {}.",
                        address
                    ));
                }
            },
            op::BRC => {
                let taken = self.condition(d as u8);
                let destination = (address & !(isa::BRANCH_PAGE_SIZE - 1)) | (word & 0x3F);
                let name = isa::condition_name(d as u8);
                if taken {
                    next = destination;
                    output = format!("{} true, PC = {}", name, destination);
                } else {
                    output = format!("{} false, no jump", name);
                }
            }
            op::MLD => {
                let location = self.ram_address(offset);
                let value = self.ram[location];
                self.write_register(d, value);
                output = format!("${} = ram[{}] = {}", d, location, value);
            }
            op::MST => {
                let location = self.ram_address(offset);
                let value = self.read_register(d);
                self.ram[location] = value;
                self.last_write = Some(location);
                output = format!("ram[{}] = {}", location, value);
            }
            op::PST => {
                let value = self.read_register(d);
                self.port_write(port_number, value);
                output = format!("{} <- {}", isa::port_label(port_number), value);
            }
            op::PLD => {
                let value = self.port_read(port_number);
                self.write_register(d, value);
                output = format!("${} = {} ({})", d, value, isa::port_label(port_number));
            }
            op::LDI => {
                self.write_register(d, immediate);
                output = format!("${} = {}", d, immediate);
            }
            op::MOV => {
                let value = self.read_register(a);
                self.write_register(d, value);
                output = format!("${} = {}", d, value);
            }
            op::INC => {
                let x = self.read_register(a);
                let result = self.add(x, 1, 0);
                output = self.alu_write(d, result);
            }
            op::DEC => {
                let x = self.read_register(a);
                let result = self.sub(x, 1);
                output = self.alu_write(d, result);
            }
            op::NEG => {
                let x = self.read_register(a);
                let result = self.sub(0, x);
                output = self.alu_write(d, result);
            }
            op::ADD => {
                let x = self.read_register(a);
                let y = self.read_register(b);
                let result = self.add(x, y, 0);
                output = self.alu_write(d, result);
            }
            op::ADC => {
                let x = self.read_register(a);
                let y = self.read_register(b);
                let carry_in = self.flags.carry as u8;
                let result = self.add(x, y, carry_in);
                output = self.alu_write(d, result);
            }
            op::ADI => {
                let x = self.read_register(d);
                let result = self.add(x, immediate, 0);
                output = self.alu_write(d, result);
            }
            op::SUB => {
                let x = self.read_register(a);
                let y = self.read_register(b);
                let result = self.sub(x, y);
                output = self.alu_write(d, result);
            }
            op::SBI => {
                let x = self.read_register(d);
                let result = self.sub(x, immediate);
                output = self.alu_write(d, result);
            }
            op::AND => {
                let result = self.read_register(a) & self.read_register(b);
                self.set_flags(result, false);
                output = self.alu_write(d, result);
            }
            op::OR => {
                let result = self.read_register(a) | self.read_register(b);
                self.set_flags(result, false);
                output = self.alu_write(d, result);
            }
            op::XOR => {
                let result = self.read_register(a) ^ self.read_register(b);
                self.set_flags(result, false);
                output = self.alu_write(d, result);
            }
            op::RSH => {
                let value = self.read_register(a) as u32;
                let result = value.checked_shr(amount).unwrap_or(0) as u8;
                let carry = amount > 0 && (value.checked_shr(amount - 1).unwrap_or(0) & 1) == 1;
                self.set_flags(result, carry);
                output = self.alu_write(d, result);
            }
            op::LSH => {
                let value = self.read_register(a) as u32;
                let shifted = value.checked_shl(amount).unwrap_or(0);
                let result = shifted as u8;
                let carry = ((shifted >> 8) & 1) == 1;
                self.set_flags(result, carry);
                output = self.alu_write(d, result);
            }
            op::CMP => {
                let x = self.read_register(a);
                let y = self.read_register(b);
                let result = self.sub(x, y);
                output = format!("{} - {} = {} [{}]", x, y, result, self.flags.text());
            }
            op::CMI => {
                let x = self.read_register(d);
                let result = self.sub(x, immediate);
                output = format!("{} - {} = {} [{}]", x, immediate, result, self.flags.text());
            }
            _ => {}
        }

        if !self.halted {
            self.pc = next;
        }
        self.steps += 1;

        Ok(Trace {
            address,
            text: isa::disassemble(word, address),
            output,
        })
    }

    fn read_register(&self, index: usize) -> u8 {
        if index == 0 {
            0
        } else {
            self.regs[index]
        }
    }

    fn write_register(&mut self, index: usize, value: u8) {
        if index != 0 {
            self.regs[index] = value;
        }
    }

    fn alu_write(&mut self, index: usize, value: u8) -> String {
        self.write_register(index, value);
        format!("${} = {} [{}]", index, value, self.flags.text())
    }

    fn set_flags(&mut self, result: u8, carry: bool) {
        self.flags = Flags {
            zero: result == 0,
            carry,
            even: result & 1 == 0,
        };
    }

    fn add(&mut self, a: u8, b: u8, carry_in: u8) -> u8 {
        let total = a as u16 + b as u16 + carry_in as u16;
        let result = total as u8;
        self.set_flags(result, total > 0xFF);
        result
    }

    fn sub(&mut self, a: u8, b: u8) -> u8 {
        self.add(a, !b, 1)
    }

    fn condition(&self, code: u8) -> bool {
        let f = self.flags;
        match code {
            0 => f.zero,
            1 => !f.zero,
            2 => f.carry,
            3 => !f.carry,
            4 => f.even,
            5 => !f.even,
            6 => f.carry && !f.zero,
            _ => !f.carry || f.zero,
        }
    }

    fn ram_address(&self, offset: usize) -> usize {
        let pages = RAM_SIZE / RAM_PAGE_SIZE;
        (self.ram_page as usize % pages) * RAM_PAGE_SIZE + offset % RAM_PAGE_SIZE
    }

    fn pixel_index(&self) -> Option<usize> {
        let x = self.pixel_x as usize;
        let y = self.pixel_y as usize;
        if x < self.screen_width && y < self.screen_height {
            Some(y * self.screen_width + x)
        } else {
            None
        }
    }

    fn next_random(&mut self) -> u8 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x & 0xFF) as u8
    }

    fn port_write(&mut self, port_number: u8, value: u8) {
        match port_number {
            ports::PIXEL_X => self.pixel_x = value,
            ports::PIXEL_Y => self.pixel_y = value,
            ports::DRAW_PIXEL => {
                if let Some(index) = self.pixel_index() {
                    self.buffer[index] = true;
                }
            }
            ports::CLEAR_PIXEL => {
                if let Some(index) = self.pixel_index() {
                    self.buffer[index] = false;
                }
            }
            ports::BUFFER_SCREEN => self.screen.copy_from_slice(&self.buffer),
            ports::CLEAR_BUFFER => self.buffer.fill(false),
            ports::SHOW_NUMBER => self.number = Some(value),
            ports::CLEAR_NUMBER => self.number = None,
            ports::SIGNED_MODE => self.signed_mode = true,
            ports::UNSIGNED_MODE => self.signed_mode = false,
            ports::RAM_PAGE => self.ram_page = value,
            _ => {}
        }
    }

    fn port_read(&mut self, port_number: u8) -> u8 {
        match port_number {
            ports::LOAD_PIXEL => match self.pixel_index() {
                Some(index) => self.buffer[index] as u8,
                None => 0,
            },
            ports::RNG => self.next_random(),
            ports::RAM_PAGE => self.ram_page,
            _ => 0,
        }
    }
}
