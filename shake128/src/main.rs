use std::env;
use std::io::{self, Read};

const _LANE_SIZE: usize = 8; 
const WIDTH: usize = 25;   
const RATE_BYTES: usize = 168; //1344 bits=168 bytes

const ROUND_CONSTANTS: [u64; 24] = [ //iota round constants
    0x0000000000000001, 0x0000000000008082, 0x800000000000808A, 0x8000000080008000,
    0x000000000000808B, 0x0000000080000001, 0x8000000080008081, 0x8000000000008009,
    0x000000000000008A, 0x0000000000000088, 0x0000000080008009, 0x000000008000000A,
    0x000000008000808B, 0x800000000000008B, 0x8000000000008089, 0x8000000000008003,
    0x8000000000008002, 0x8000000000000080, 0x000000000000800A, 0x800000008000000A,
    0x8000000080008081, 0x8000000000008080, 0x0000000080000001, 0x8000000080008008,
];

const RHO_OFFSETS: [[u32; 5]; 5] = [
    [0, 36, 3, 41, 18],
    [1, 44, 10, 45, 2],
    [62, 6, 43, 15, 61],
    [28, 55, 25, 21, 56],
    [27, 20, 39, 8, 14],
];

struct Shake128 {
    state: [u64; WIDTH], 
    offset: usize,
}

impl Shake128 {
    fn new() -> Self {
        Shake128 {
            state: [0u64; WIDTH],
            offset: 0,
        }
    }

    fn index(x: usize, y: usize) -> usize {
        x + 5 * y
    }

    fn theta(&mut self) {
        let mut c = [0u64; 5];
        let mut d = [0u64; 5];

        //get the column parities from the state
        for x in 0..5 {
            c[x] = self.state[Self::index(x, 0)]
                 ^ self.state[Self::index(x, 1)]
                 ^ self.state[Self::index(x, 2)]
                 ^ self.state[Self::index(x, 3)]
                 ^ self.state[Self::index(x, 4)];
        }

        for x in 0..5 {
            d[x] = c[(x + 4) % 5] ^ c[(x + 1) % 5].rotate_left(1);
        }

        for x in 0..5 {
            for y in 0..5 {
                self.state[Self::index(x, y)] ^= d[x];
            }
        }
    }

    fn rho(&mut self) {
        for x in 0..5 {
            for y in 0..5 {
                let idx = Self::index(x, y);
                self.state[idx] = self.state[idx].rotate_left(RHO_OFFSETS[x][y]);
            }
        }
    }

    fn pi(&mut self) {
        let mut new_state = [0u64; WIDTH];
        for x in 0..5 {
            for y in 0..5 {
                let new_y = (2 * x + 3 * y) % 5;
                let new_x = y;
                new_state[Self::index(new_x, new_y)] = self.state[Self::index(x, y)];
            }
        }
        self.state = new_state;
    }

    fn chi(&mut self) {
        let mut new_state = [0u64; WIDTH];
        for y in 0..5 {
            for x in 0..5 {
                let current = self.state[Self::index(x, y)];
                let next_1 = self.state[Self::index((x + 1) % 5, y)];
                let next_2 = self.state[Self::index((x + 2) % 5, y)];
                new_state[Self::index(x, y)] = current ^ ((!next_1) & next_2);
            }
        }
        self.state = new_state;
    }

    fn iota(&mut self, round: usize) {
        self.state[Self::index(0, 0)] ^= ROUND_CONSTANTS[round];
    }

    fn permute(&mut self) { //make the complete permutation KECCAK
        for round in 0..24 {
            self.theta();
            self.rho();
            self.pi();
            self.chi();
            self.iota(round);
        }
    }

    fn xor_byte(&mut self, byte: u8, offset: usize) {
        let lane_idx = offset / 8;
        let byte_in_lane = offset % 8;
        self.state[lane_idx] ^= (byte as u64) << (8 * byte_in_lane);
    }

    fn absorb(&mut self, input: &[u8]) {
        for &byte in input {
            self.xor_byte(byte, self.offset);
            self.offset += 1;

            if self.offset == RATE_BYTES {
                self.intermediate_values("Input of permutation"); 
                self.permute();
                self.intermediate_values("State after permutation");
                self.offset = 0;
            }
        }
    }

    fn finalize(&mut self) {
        self.xor_byte(0x1F, self.offset);
        self.xor_byte(0x80, RATE_BYTES - 1);
        
        self.intermediate_values("Input of permutation");
        self.permute();
        self.intermediate_values("State after permutation");
        self.offset = 0;
    }

    fn squeeze(&mut self, output_len: usize) {
        let mut bytes_printed = 0;
        
        while bytes_printed < output_len {
            //how many bytes we can take from the current state
            let remaining_needed = output_len - bytes_printed;
            let bytes_available = RATE_BYTES - self.offset;
            let to_take = std::cmp::min(remaining_needed, bytes_available);

            for _ in 0..to_take {
                let lane_idx = self.offset / 8;
                let byte_in_lane = self.offset % 8;
                let byte = ((self.state[lane_idx] >> (8 * byte_in_lane)) & 0xFF) as u8;
                print!("{:02x}", byte);
                self.offset += 1;
                bytes_printed += 1;
            }

            if bytes_printed < output_len { //needing more bytes and finished the block, permute
                self.permute();
                self.offset = 0;
            }
        }
        println!();
    }

    fn intermediate_values(&self, label: &str) {
        println!("{}:", label);
        for i in 0..25 {
            let bytes = self.state[i].to_le_bytes();
            for b in bytes {
                print!("{:02X} ", b);
            }
            if (i + 1) % 8 == 0 { println!(); }
        }
        println!();
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() != 2 {
        eprintln!("Using: ./shake128 <num_bytes>");
        std::process::exit(1);
    }
    let output_len: usize = match args[1].parse() {
        Ok(n) => n,
        Err(_) => {
            eprintln!("Error: num of bytes must be a positive int");
            std::process::exit(1);
        }
    };

    let mut shake = Shake128::new();
    let stdin = io::stdin();
    let mut handle = stdin.lock();
    let mut buffer = [0u8; 1024]; 

    loop {
        match handle.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                shake.absorb(&buffer[..n]);
            }
            Err(e) => {
                eprintln!("Error reading stdin: {}", e);
                std::process::exit(1);
            }
        }
    }
    shake.finalize();
    shake.squeeze(output_len);

}