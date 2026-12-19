//! Pure-Rust compact QR Code encoder (Byte mode, ECC Level M, Versions 1..6) for QR Studio and Wi-Fi Share.

pub struct QrMatrix {
    pub size: usize,
    pub modules: Vec<bool>,
}

impl QrMatrix {
    pub fn get(&self, r: usize, c: usize) -> bool {
        self.modules.get(r * self.size + c).copied().unwrap_or(false)
    }

    pub fn to_svg(&self, rounded: bool) -> String {
        let quiet = 2usize;
        let dim = self.size + quiet * 2;
        let mut s = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {dim} {dim}\" width=\"256\" height=\"256\">\
             <rect width=\"{dim}\" height=\"{dim}\" rx=\"2\" fill=\"#ffffff\"/>"
        );
        for r in 0..self.size {
            for c in 0..self.size {
                if self.get(r, c) {
                    let x = c + quiet;
                    let y = r + quiet;
                    if rounded {
                        s.push_str(&format!(
                            "<rect x=\"{x}.06\" y=\"{y}.06\" width=\"0.88\" height=\"0.88\" rx=\"0.35\" fill=\"#05070B\"/>"
                        ));
                    } else {
                        s.push_str(&format!(
                            "<rect x=\"{x}\" y=\"{y}\" width=\"1\" height=\"1\" fill=\"#05070B\"/>"
                        ));
                    }
                }
            }
        }
        s.push_str("</svg>");
        s
    }
}

// Byte-mode capacity & EC count per block for ECC Level M, Versions 1..=6 (1 block each up to V3; V4..6 split into 2 blocks).
struct VerSpec {
    ver: usize,
    size: usize,
    data_bytes: usize,
    ec_per_block: usize,
    blocks: usize,
    align: Option<usize>,
}

const SPECS: &[VerSpec] = &[
    VerSpec { ver: 1, size: 21, data_bytes: 16, ec_per_block: 10, blocks: 1, align: None },
    VerSpec { ver: 2, size: 25, data_bytes: 28, ec_per_block: 16, blocks: 1, align: Some(18) },
    VerSpec { ver: 3, size: 29, data_bytes: 44, ec_per_block: 26, blocks: 1, align: Some(22) },
    VerSpec { ver: 4, size: 33, data_bytes: 64, ec_per_block: 18, blocks: 2, align: Some(26) },
    VerSpec { ver: 5, size: 37, data_bytes: 86, ec_per_block: 24, blocks: 2, align: Some(30) },
    VerSpec { ver: 6, size: 41, data_bytes: 108, ec_per_block: 16, blocks: 4, align: Some(34) },
];

fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut r = 0u8;
    while b > 0 {
        if (b & 1) != 0 {
            r ^= a;
        }
        let hi = a & 0x80;
        a <<= 1;
        if hi != 0 {
            a ^= 0x1D;
        }
        b >>= 1;
    }
    r
}

fn rs_generator(degree: usize) -> Vec<u8> {
    let mut gen = vec![1u8];
    let mut alpha = 1u8;
    for _ in 0..degree {
        let mut next = vec![0u8; gen.len() + 1];
        for (i, &g) in gen.iter().enumerate() {
            next[i] ^= g;
            next[i + 1] ^= gf_mul(g, alpha);
        }
        gen = next;
        alpha = gf_mul(alpha, 2);
    }
    gen
}

fn rs_remainder(data: &[u8], ec_len: usize) -> Vec<u8> {
    let gen = rs_generator(ec_len);
    let mut buf = vec![0u8; data.len() + ec_len];
    buf[..data.len()].copy_from_slice(data);
    for i in 0..data.len() {
        let coef = buf[i];
        if coef != 0 {
            for j in 0..gen.len() {
                buf[i + j] ^= gf_mul(gen[j], coef);
            }
        }
    }
    buf[data.len()..].to_vec()
}

pub fn encode_qr(input: &str) -> QrMatrix {
    let bytes = input.as_bytes();
    let max_fit = SPECS.last().unwrap().data_bytes - 2;
    let payload = if bytes.len() > max_fit { &bytes[..max_fit] } else { bytes };
    let spec = SPECS
        .iter()
        .find(|s| payload.len() + 2 <= s.data_bytes)
        .unwrap_or(SPECS.last().unwrap());

    // Build bit stream: 0100 (Byte), 8-bit length, data, 0000 terminator, pad bytes 0xEC/0x11
    let mut bits = Vec::with_capacity(spec.data_bytes * 8);
    let push_bits = |v: u32, n: usize, dst: &mut Vec<bool>| {
        for i in (0..n).rev() {
            dst.push(((v >> i) & 1) != 0);
        }
    };
    push_bits(0b0100, 4, &mut bits);
    push_bits(payload.len() as u32, 8, &mut bits);
    for &b in payload {
        push_bits(b as u32, 8, &mut bits);
    }
    let cap_bits = spec.data_bytes * 8;
    let term = (cap_bits - bits.len()).min(4);
    push_bits(0, term, &mut bits);
    while bits.len() % 8 != 0 {
        bits.push(false);
    }
    let mut data_cw = Vec::with_capacity(spec.data_bytes);
    for ch in bits.chunks(8) {
        let mut byte = 0u8;
        for &bit in ch {
            byte = (byte << 1) | (bit as u8);
        }
        data_cw.push(byte);
    }
    let pads = [0xECu8, 0x11u8];
    let mut pi = 0usize;
    while data_cw.len() < spec.data_bytes {
        data_cw.push(pads[pi % 2]);
        pi += 1;
    }

    // Split blocks, compute RS EC, interleave
    let per_block = spec.data_bytes / spec.blocks;
    let mut d_blocks = Vec::new();
    let mut e_blocks = Vec::new();
    for b in 0..spec.blocks {
        let slice = &data_cw[b * per_block..(b + 1) * per_block];
        d_blocks.push(slice.to_vec());
        e_blocks.push(rs_remainder(slice, spec.ec_per_block));
    }
    let mut codewords = Vec::new();
    for i in 0..per_block {
        for db in &d_blocks {
            codewords.push(db[i]);
        }
    }
    for i in 0..spec.ec_per_block {
        for eb in &e_blocks {
            codewords.push(eb[i]);
        }
    }

    // Place patterns
    let n = spec.size;
    let mut grid = vec![None::<bool>; n * n];
    let mut reserved = vec![false; n * n];
    let mut set_fn = |r: isize, c: isize, val: bool| {
        if r >= 0 && c >= 0 && (r as usize) < n && (c as usize) < n {
            let idx = (r as usize) * n + (c as usize);
            grid[idx] = Some(val);
            reserved[idx] = true;
        }
    };

    let draw_finder = |top: isize, left: isize, set: &mut dyn FnMut(isize, isize, bool)| {
        for dr in -1..=7 {
            for dc in -1..=7 {
                let inside = dr >= 0 && dr <= 6 && dc >= 0 && dc <= 6;
                let border = inside && (dr == 0 || dr == 6 || dc == 0 || dc == 6);
                let center = inside && dr >= 2 && dr <= 4 && dc >= 2 && dc <= 4;
                set(top + dr, left + dc, border || center);
            }
        }
    };
    draw_finder(0, 0, &mut set_fn);
    draw_finder(0, n as isize - 7, &mut set_fn);
    draw_finder(n as isize - 7, 0, &mut set_fn);

    if let Some(pos) = spec.align {
        let p = pos as isize;
        for dr in -2isize..=2isize {
            for dc in -2isize..=2isize {
                let v = dr.abs() == 2 || dc.abs() == 2 || (dr == 0 && dc == 0);
                set_fn(p + dr, p + dc, v);
            }
        }
    }
    for i in 8..(n - 8) {
        set_fn(6, i as isize, i % 2 == 0);
        set_fn(i as isize, 6, i % 2 == 0);
    }
    set_fn(4 * spec.ver as isize + 9, 8, true);

    // Reserve format strips
    for i in 0..9 {
        if i != 6 {
            reserved[8 * n + i] = true;
            reserved[i * n + 8] = true;
        }
    }
    for i in 0..8 {
        reserved[8 * n + (n - 1 - i)] = true;
        reserved[(n - 1 - i) * n + 8] = true;
    }

    // Place data bits zigzag with mask 0 ((r + c) % 2 == 0)
    let mut bit_idx = 0usize;
    let total_bits = codewords.len() * 8;
    let mut col = (n as isize) - 1;
    let mut upward = true;
    while col > 0 {
        if col == 6 {
            col -= 1;
        }
        for step in 0..n {
            let r = if upward { n - 1 - step } else { step };
            for dc in [0isize, -1isize] {
                let c = (col + dc) as usize;
                let idx = r * n + c;
                if !reserved[idx] {
                    let raw = if bit_idx < total_bits {
                        ((codewords[bit_idx / 8] >> (7 - (bit_idx % 8))) & 1) != 0
                    } else {
                        false
                    };
                    bit_idx += 1;
                    let mask = ((r + c) % 2) == 0;
                    grid[idx] = Some(raw ^ mask);
                }
            }
        }
        upward = !upward;
        col -= 2;
    }

    // Format info for ECC M (00) + mask 0 (000) -> 5-bit 00000 -> BCH+XOR 0x5412 -> 101010000010010
    let fmt: u16 = 0b101010000010010;
    let fbit = |i: usize| ((fmt >> i) & 1) != 0;
    let coords_a = [
        (8, 0), (8, 1), (8, 2), (8, 3), (8, 4), (8, 5), (8, 7), (8, 8),
        (7, 8), (5, 8), (4, 8), (3, 8), (2, 8), (1, 8), (0, 8),
    ];
    for (k, &(r, c)) in coords_a.iter().enumerate() {
        grid[r * n + c] = Some(fbit(14 - k));
    }
    for k in 0..7 {
        grid[(n - 1 - k) * n + 8] = Some(fbit(k));
    }
    for k in 0..8 {
        grid[8 * n + (n - 8 + k)] = Some(fbit(7 + k));
    }

    QrMatrix {
        size: n,
        modules: grid.into_iter().map(|v| v.unwrap_or(false)).collect(),
    }
}
