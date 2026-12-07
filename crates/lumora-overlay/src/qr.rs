//! Compact QR Code Version 3 (29x29, Byte mode, Error Correction Low) encoder.
//! Encodes local LAN transfer URLs up to 53 ASCII bytes cleanly without external crates.

pub struct QrMatrix {
    pub size: usize,
    pub modules: Vec<bool>,
}

const SIZE: usize = 29;
const DATA_CODEWORDS: usize = 55;
const EC_CODEWORDS: usize = 15;

pub fn encode_qr(text: &str) -> QrMatrix {
    let bytes = text.as_bytes();
    let len = bytes.len().min(53);
    let payload = &bytes[..len];

    // Bit stream: 4-bit mode (0100 byte) + 8-bit length + payload + terminator
    let mut bits = Vec::with_capacity(DATA_CODEWORDS * 8);
    push_bits(&mut bits, 0b0100, 4);
    push_bits(&mut bits, len as u32, 8);
    for &b in payload {
        push_bits(&mut bits, b as u32, 8);
    }
    let max_bits = DATA_CODEWORDS * 8;
    let term = (max_bits - bits.len()).min(4);
    push_bits(&mut bits, 0, term);
    while bits.len() % 8 != 0 {
        bits.push(false);
    }
    let mut pad_toggle = true;
    while bits.len() < max_bits {
        push_bits(&mut bits, if pad_toggle { 0xEC } else { 0x11 }, 8);
        pad_toggle = !pad_toggle;
    }

    let mut data_cw = [0u8; DATA_CODEWORDS];
    for (i, chunk) in bits.chunks(8).enumerate() {
        let mut val = 0u8;
        for (b, &bit) in chunk.iter().enumerate() {
            if bit {
                val |= 1 << (7 - b);
            }
        }
        data_cw[i] = val;
    }

    let ec_cw = rs_ec(&data_cw, EC_CODEWORDS);
    let mut all_cw = Vec::with_capacity(DATA_CODEWORDS + EC_CODEWORDS);
    all_cw.extend_from_slice(&data_cw);
    all_cw.extend_from_slice(&ec_cw);

    let mut grid = [false; SIZE * SIZE];
    let mut reserved = [false; SIZE * SIZE];

    place_finder(&mut grid, &mut reserved, 0, 0);
    place_finder(&mut grid, &mut reserved, SIZE - 7, 0);
    place_finder(&mut grid, &mut reserved, 0, SIZE - 7);
    place_alignment(&mut grid, &mut reserved, 22, 22);

    // Separators & timing patterns
    for i in 0..8 {
        set_mod(&mut grid, &mut reserved, 7, i, false);
        set_mod(&mut grid, &mut reserved, i, 7, false);
        set_mod(&mut grid, &mut reserved, SIZE - 8, i, false);
        set_mod(&mut grid, &mut reserved, SIZE - 1 - i, 7, false);
        set_mod(&mut grid, &mut reserved, 7, SIZE - 1 - i, false);
        set_mod(&mut grid, &mut reserved, i, SIZE - 8, false);
    }
    for i in 8..SIZE - 8 {
        set_mod(&mut grid, &mut reserved, i, 6, i % 2 == 0);
        set_mod(&mut grid, &mut reserved, 6, i, i % 2 == 0);
    }
    set_mod(&mut grid, &mut reserved, 8, SIZE - 8, true);

    // Reserve format info bits
    for i in 0..9 {
        if i != 6 {
            reserved[8 * SIZE + i] = true;
            reserved[i * SIZE + 8] = true;
        }
    }
    for i in 0..8 {
        reserved[8 * SIZE + (SIZE - 1 - i)] = true;
        reserved[(SIZE - 1 - i) * SIZE + 8] = true;
    }

    // Place data + EC bits using standard zigzag
    let mut cw_bit_idx = 0usize;
    let total_bits = all_cw.len() * 8;
    let mut col = (SIZE - 1) as isize;
    let mut upward = true;
    while col > 0 {
        if col == 6 {
            col -= 1;
        }
        for step in 0..SIZE {
            let row = if upward { SIZE - 1 - step } else { step };
            for dx in 0..2 {
                let c = (col - dx) as usize;
                let idx = row * SIZE + c;
                if !reserved[idx] {
                    let bit = if cw_bit_idx < total_bits {
                        let b = all_cw[cw_bit_idx / 8];
                        ((b >> (7 - (cw_bit_idx % 8))) & 1) != 0
                    } else {
                        false
                    };
                    cw_bit_idx += 1;
                    // Apply mask 0 ((row + col) % 2 == 0)
                    let masked = bit ^ ((row + c) % 2 == 0);
                    grid[idx] = masked;
                }
            }
        }
        upward = !upward;
        col -= 2;
    }

    // Format info for Error Correction Level L (01) + Mask 0 (000) -> 0b01000
    // Precomputed BCH(15,5) masked with 0x5412 = 0b111011111000100 = 0x77C4
    let fmt_bits: u16 = 0b111011111000100;
    for i in 0..6 {
        let bit = ((fmt_bits >> (14 - i)) & 1) != 0;
        grid[8 * SIZE + i] = bit;
        grid[(SIZE - 1 - i) * SIZE + 8] = bit;
    }
    grid[8 * SIZE + 7] = ((fmt_bits >> 8) & 1) != 0;
    grid[(SIZE - 7) * SIZE + 8] = ((fmt_bits >> 8) & 1) != 0;
    grid[8 * SIZE + 8] = ((fmt_bits >> 7) & 1) != 0;
    grid[7 * SIZE + 8] = ((fmt_bits >> 6) & 1) != 0;
    grid[8 * SIZE + (SIZE - 8)] = ((fmt_bits >> 7) & 1) != 0;
    for i in 0..6 {
        let bit = ((fmt_bits >> (5 - i)) & 1) != 0;
        grid[(5 - i) * SIZE + 8] = bit;
        grid[8 * SIZE + (SIZE - 6 + i)] = bit;
    }

    QrMatrix {
        size: SIZE,
        modules: grid.to_vec(),
    }
}

fn push_bits(out: &mut Vec<bool>, val: u32, count: usize) {
    for i in (0..count).rev() {
        out.push(((val >> i) & 1) != 0);
    }
}

fn set_mod(grid: &mut [bool], reserved: &mut [bool], x: usize, y: usize, val: bool) {
    let idx = y * SIZE + x;
    grid[idx] = val;
    reserved[idx] = true;
}

fn place_finder(grid: &mut [bool], reserved: &mut [bool], x0: usize, y0: usize) {
    for dy in 0..7 {
        for dx in 0..7 {
            let border = dx == 0 || dx == 6 || dy == 0 || dy == 6;
            let inner = (2..=4).contains(&dx) && (2..=4).contains(&dy);
            set_mod(grid, reserved, x0 + dx, y0 + dy, border || inner);
        }
    }
}

fn place_alignment(grid: &mut [bool], reserved: &mut [bool], cx: usize, cy: usize) {
    for dy in -2i32..=2 {
        for dx in -2i32..=2 {
            let val = dx.abs() == 2 || dy.abs() == 2 || (dx == 0 && dy == 0);
            set_mod(
                grid,
                reserved,
                (cx as i32 + dx) as usize,
                (cy as i32 + dy) as usize,
                val,
            );
        }
    }
}

fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut p = 0u8;
    for _ in 0..8 {
        if (b & 1) != 0 {
            p ^= a;
        }
        let hi = (a & 0x80) != 0;
        a <<= 1;
        if hi {
            a ^= 0x1D;
        }
        b >>= 1;
    }
    p
}

fn rs_ec(data: &[u8], ec_len: usize) -> Vec<u8> {
    // Compute generator polynomial in GF(256)
    let mut gen = vec![1u8];
    let mut alpha_pow = 1u8;
    for _ in 0..ec_len {
        let mut next = vec![0u8; gen.len() + 1];
        for (i, &c) in gen.iter().enumerate() {
            next[i] ^= c;
            next[i + 1] ^= gf_mul(c, alpha_pow);
        }
        gen = next;
        alpha_pow = gf_mul(alpha_pow, 2);
    }

    let mut rem = vec![0u8; ec_len];
    for &b in data {
        let factor = b ^ rem[0];
        rem.remove(0);
        rem.push(0);
        if factor != 0 {
            for i in 0..ec_len {
                rem[i] ^= gf_mul(gen[i + 1], factor);
            }
        }
    }
    rem
}
