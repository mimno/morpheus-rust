//! A small compressor for packed libraries.
//!
//! It predicts each bit from several contexts, mixes the predictions, and
//! codes the bit arithmetically, in the manner of Matt Mahoney's lpaq. That is
//! slower than gzip or Brotli, but the files are much smaller, and the decoder
//! takes little code.

use std::io;

const CONTEXTS: usize = 7;
const INPUTS: usize = 2 * CONTEXTS + 1;
/// Number of bits in the index of a context's table.
const TABLE: u32 = 18;
/// The highest count kept with a prediction: how slowly it may adapt.
const LIMIT: u32 = 250;

/// The logistic function, from -2047..=2047 (8 bits of fraction) to 0..4096.
fn squash(x: i32) -> i32 {
    const KNOTS: [i32; 33] = [
        1, 2, 3, 6, 10, 16, 27, 45, 73, 120, 194, 310, 488, 747, 1101, 1546, 2047, 2549, 2994,
        3348, 3607, 3785, 3901, 3975, 4022, 4050, 4068, 4079, 4085, 4089, 4092, 4093, 4094,
    ];
    let x = x.clamp(-2047, 2047) + 2048;
    let (i, w) = ((x >> 7) as usize, x & 127);
    (KNOTS[i] * (128 - w) + KNOTS[i + 1] * w + 64) >> 7
}

struct Model {
    /// The inverse of `squash`.
    stretch: [i16; 4096],
    /// How fast a prediction adapts, by count; 12 bits of fraction.
    rates: [i32; 1024],
    /// 22 bits of probability and 10 bits of count, for each context.
    slots: Vec<u32>,
    chosen: [usize; CONTEXTS],
    hashes: [u32; CONTEXTS],
    inputs: [i32; INPUTS],
    weights: Vec<i32>,
    weight_set: usize,
    /// Corrects the mixed prediction, given the last byte.
    refine: Vec<u32>,
    refine_at: usize,
    /// The bits of the current byte so far, after a 1.
    partial: usize,
    /// The last 8 bytes.
    history: u64,
    /// Hash of the line so far, and bytes in it.
    line: u32,
    column: u32,
    /// What was above in the previous line.
    above: Vec<u8>,
    current: Vec<u8>,
    stream: u32,
    mixed: i32,
    p: i32,
}

impl Model {
    fn new() -> Model {
        let mut stretch = [0i16; 4096];
        let mut next = 0;
        for x in -2047..=2047 {
            for s in &mut stretch[next..=squash(x) as usize] {
                *s = x as i16;
            }
            next = next.max(squash(x) as usize + 1);
        }
        stretch[next..].fill(2047);
        let mut model = Model {
            stretch,
            rates: std::array::from_fn(|n| (2 << 12) / (2 * n as i32 + 3)),
            slots: vec![1 << 31; CONTEXTS << TABLE],
            chosen: [0; CONTEXTS],
            hashes: [0; CONTEXTS],
            inputs: [0; INPUTS],
            weights: vec![(1 << 16) / 5; INPUTS * 256 * 16],
            weight_set: 0,
            refine: Vec::new(),
            refine_at: 0,
            partial: 1,
            history: 0,
            line: 0,
            column: 0,
            above: Vec::new(),
            current: Vec::new(),
            stream: 0,
            mixed: 0,
            p: 2048,
        };
        for _ in 0..0x10000 / 32 {
            let knots = (0..33).map(|j| (squash((j - 16) * 128) as u32) << 20);
            model.refine.extend(knots.take(32));
        }
        model.start_stream(0);
        model
    }

    fn start_stream(&mut self, n: usize) {
        self.stream = n as u32 % 16;
        self.history = 0;
        self.line = 0;
        self.column = 0;
        self.above.clear();
        self.current.clear();
        self.set_contexts();
        self.predict();
    }

    fn set_contexts(&mut self) {
        let h = self.history;
        let above = self.above.get(self.column as usize).copied().unwrap_or(0) as u64;
        let last = h & 0xff;
        let contexts = [
            0,
            last,
            h & 0xffff,
            h & 0xff_ffff,
            h & 0xffff_ffff,
            self.line as u64 | 1 << 40,
            above << 8 | last | (self.column.min(255) as u64) << 16 | 1 << 41,
        ];
        for (i, c) in contexts.into_iter().enumerate() {
            let c = (c << 8 | (self.stream as u64) << 4 | i as u64).wrapping_add(1);
            self.hashes[i] = (c.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32) as u32;
        }
    }

    fn predict(&mut self) {
        for i in 0..CONTEXTS {
            let h = self.hashes[i].wrapping_add(self.partial as u32 * 0x9e35_79b1);
            let h = (h ^ h >> 15).wrapping_mul(0x85eb_ca6b);
            let at = i << TABLE | (h >> (32 - TABLE)) as usize;
            self.chosen[i] = at;
            let slot = self.slots[at];
            let (p, count) = ((slot >> 20) as usize, (slot & 1023) as i32);
            // A prediction that has never been used says nothing.
            let s = if count == 0 {
                0
            } else {
                self.stretch[p] as i32
            };
            self.inputs[2 * i] = s;
            self.inputs[2 * i + 1] = s * count.min(24) / 16;
        }
        self.inputs[INPUTS - 1] = 256;
        self.weight_set = (self.stream as usize * 256 + self.partial) * INPUTS;
        let weights = &self.weights[self.weight_set..][..INPUTS];
        let sum: i32 = self
            .inputs
            .iter()
            .zip(weights)
            .map(|(&x, &w)| x.wrapping_mul(w) >> 8)
            .sum();
        let x = (sum >> 8).clamp(-2047, 2047);
        self.mixed = squash(x);

        let (i, w) = (((x + 2048) >> 7) as usize, (x + 2048) & 127);
        let set = (self.stream as usize % 8) << 8 | self.partial;
        let at = (set * 32 + i.min(30)) % (self.refine.len() - 1);
        self.refine_at = at + (w > 63) as usize;
        let (a, b) = (
            (self.refine[at] >> 20) as i32,
            (self.refine[at + 1] >> 20) as i32,
        );
        let refined = (a * (128 - w) + b * w) >> 7;
        self.p = ((self.mixed + refined) >> 1).clamp(1, 4095);
    }

    fn update(&mut self, bit: u32) {
        let error = (((bit as i32) << 12) - self.mixed) * 10;
        for (w, &x) in self.weights[self.weight_set..][..INPUTS]
            .iter_mut()
            .zip(&self.inputs)
        {
            *w = w.wrapping_add((x * error + 0x2000) >> 14);
        }
        for &at in &self.chosen {
            let slot = self.slots[at];
            let (p, count) = ((slot >> 10) as i32, slot & 1023);
            let target = if bit == 1 { (1 << 22) - 1 } else { 0 };
            let p = p + (((target - p) >> 3) * self.rates[count as usize] >> 9);
            self.slots[at] = (p as u32) << 10 | (count + 1).min(LIMIT);
        }
        let r = &mut self.refine[self.refine_at];
        *r = if bit == 1 {
            *r + ((u32::MAX - *r) >> 6)
        } else {
            *r - (*r >> 6)
        };

        self.partial = self.partial << 1 | bit as usize;
        if self.partial >= 256 {
            let c = self.partial as u8;
            self.partial = 1;
            self.history = self.history << 8 | c as u64;
            if c == b'\n' {
                self.line = 0;
                self.column = 0;
                std::mem::swap(&mut self.above, &mut self.current);
                self.current.clear();
            } else {
                self.line = (self.line + c as u32 + 1).wrapping_mul(0x2c9_277b5);
                self.column += 1;
                self.current.push(c);
            }
            self.set_contexts();
        }
        self.predict();
    }
}

/// The part of `low..=high` that stands for a 1.
fn middle(low: u32, high: u32, p: i32) -> u32 {
    low + (((high - low) as u64 * p as u64) >> 12) as u32
}

fn put_size(out: &mut Vec<u8>, n: usize) {
    out.extend((n as u32).to_le_bytes());
}

/// Compress some streams of data, each of which has statistics of its own.
pub fn squeeze(streams: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![streams.len() as u8];
    streams.iter().for_each(|s| put_size(&mut out, s.len()));
    let mut model = Model::new();
    let (mut low, mut high) = (0u32, u32::MAX);
    for (n, stream) in streams.iter().enumerate() {
        model.start_stream(n);
        for &c in stream {
            for shift in (0..8).rev() {
                let bit = (c >> shift & 1) as u32;
                let mid = middle(low, high, model.p);
                if bit == 1 {
                    high = mid;
                } else {
                    low = mid + 1;
                }
                model.update(bit);
                while (low ^ high) >> 24 == 0 {
                    out.push((high >> 24) as u8);
                    low <<= 8;
                    high = high << 8 | 255;
                }
            }
        }
    }
    out.extend((low + (high - low) / 2).to_be_bytes());
    out
}

/// Undo [`squeeze`].
pub fn unsqueeze(data: &[u8]) -> io::Result<Vec<Vec<u8>>> {
    let mut work = Unsqueezer::new(data.to_vec())?;
    while !work.step(1 << 20) {}
    Ok(work.streams)
}

/// Undoes [`squeeze`] little by little.
pub struct Unsqueezer {
    data: Vec<u8>,
    at: usize,
    sizes: Vec<usize>,
    model: Model,
    low: u32,
    high: u32,
    code: u32,
    /// What has been decoded; complete when [`Unsqueezer::step`] says so.
    pub streams: Vec<Vec<u8>>,
}

impl Unsqueezer {
    pub fn new(data: Vec<u8>) -> io::Result<Unsqueezer> {
        let bad = || io::Error::new(io::ErrorKind::InvalidData, "damaged stem library");
        let at = 1 + 4 * *data.first().ok_or_else(bad)? as usize;
        let sizes = data.get(1..at).ok_or_else(bad)?.chunks_exact(4);
        let sizes: Vec<usize> = sizes
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
            .collect();
        if sizes.iter().any(|&n| n > 1 << 24) {
            return Err(bad());
        }
        let (low, high) = (0, u32::MAX);
        let (model, streams) = (Model::new(), Vec::new());
        let mut new = Unsqueezer {
            data,
            at,
            sizes,
            model,
            low,
            high,
            code: 0,
            streams,
        };
        (0..4).for_each(|_| new.shift());
        Ok(new)
    }

    fn shift(&mut self) {
        self.code = self.code << 8 | self.data.get(self.at).copied().unwrap_or(0) as u32;
        self.at += 1;
    }

    /// Decode up to `limit` bytes; true at the end.
    pub fn step(&mut self, mut limit: usize) -> bool {
        loop {
            let n = self.streams.len();
            let left = n
                .checked_sub(1)
                .map_or(0, |i| self.sizes[i] - self.streams[i].len());
            if left == 0 {
                if n == self.sizes.len() {
                    return true;
                }
                self.model.start_stream(n);
                self.streams.push(Vec::new());
                continue;
            }
            if limit == 0 {
                return false;
            }
            for _ in 0..left.min(limit) {
                let c = self.byte();
                self.streams[n - 1].push(c);
            }
            limit -= left.min(limit);
        }
    }

    fn byte(&mut self) -> u8 {
        let mut c = 0;
        for _ in 0..8 {
            let mid = middle(self.low, self.high, self.model.p);
            let bit = (self.code <= mid) as u32;
            if bit == 1 {
                self.high = mid;
            } else {
                self.low = mid + 1;
            }
            c = c << 1 | bit as u8;
            self.model.update(bit);
            while (self.low ^ self.high) >> 24 == 0 {
                self.low <<= 8;
                self.high = self.high << 8 | 255;
                self.shift();
            }
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let noise: Vec<u8> = (0..5000u32)
            .map(|i| (i.wrapping_mul(i) >> 7) as u8)
            .collect();
        let text = b"arma\nvirumque\ncano\n".repeat(200);
        let streams = vec![text, Vec::new(), noise, vec![0; 3000], vec![255]];
        let small = squeeze(&streams);
        assert!(unsqueeze(&small).unwrap() == streams);
        assert!(small.len() < 6500);
        for n in 0..25 {
            let _ = unsqueeze(&small[..n]);
        }
    }
}
