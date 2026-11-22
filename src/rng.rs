//! MT19937 with unbiased inclusive ranges. Random state is intentionally not in v12 saves.
#![forbid(unsafe_code)]
#[derive(Clone, Debug)]
pub struct Rng {
    state: [u32; 624],
    index: usize,
}
impl Rng {
    pub fn seeded(seed: u32) -> Self {
        let mut state = [0; 624];
        state[0] = seed;
        for i in 1..624 {
            state[i] = 1812433253u32
                .wrapping_mul(state[i - 1] ^ (state[i - 1] >> 30))
                .wrapping_add(i as u32);
        }
        Self { state, index: 624 }
    }
    pub fn next_u32(&mut self) -> u32 {
        if self.index == 624 {
            for i in 0..624 {
                let y = (self.state[i] & 0x80000000) | (self.state[(i + 1) % 624] & 0x7fffffff);
                self.state[i] = self.state[(i + 397) % 624]
                    ^ (y >> 1)
                    ^ if y & 1 != 0 { 0x9908b0df } else { 0 };
            }
            self.index = 0;
        }
        let mut y = self.state[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c5680;
        y ^= (y << 15) & 0xefc60000;
        y ^= y >> 18;
        y
    }
    pub fn range(&mut self, low: i32, high: i32) -> i32 {
        assert!(low <= high);
        let span = (high as i64 - low as i64 + 1) as u64;
        if span == 1u64 << 32 {
            return (self.next_u32() as i64 + low as i64) as i32;
        }
        let span = span as u32;
        let threshold = span.wrapping_neg() % span;
        loop {
            let product = self.next_u32() as u64 * span as u64;
            if product as u32 >= threshold {
                return low + (product >> 32) as i32;
            }
        }
    }
    pub fn index(&mut self, len: usize) -> usize {
        assert!(len > 0);
        self.range(0, len as i32 - 1) as usize
    }
    pub fn word(&mut self) -> u16 {
        self.range(0, 65535) as u16
    }
    pub fn byte(&mut self) -> u8 {
        self.range(0, 255) as u8
    }
    pub fn shuffle<T>(&mut self, values: &mut [T]) {
        for i in (1..values.len()).rev() {
            let j = self.index(i + 1);
            values.swap(i, j);
        }
    }
}
/// The cartridge generator at `$00:$12D0`: `s = 5s + $1357` (mod 2^16).
/// `C899` (wRNG1) holds the high byte and `C89A` the low byte. Besides explicit
/// calls, the main loop's frame wait (`$00:$02DB`) steps it on every idle pass
/// while `C86C` is 0, so its field-time state depends on timing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RomRng {
    pub state: u16,
}
impl RomRng {
    pub fn step(&mut self) {
        self.state = self.state.wrapping_mul(5).wrapping_add(0x1357);
    }
    /// wRNG1 (`C899`), the byte most callers read after a call.
    pub fn high(self) -> u8 {
        (self.state >> 8) as u8
    }
    /// HL after `ld l,[C899]; ld h,[C89A]`, the 16-bit dividend of `$1E0D` rolls.
    pub fn swapped(self) -> u16 {
        self.state.rotate_left(8)
    }
    pub fn next_high(&mut self) -> u8 {
        self.step();
        self.high()
    }
    pub fn next_swapped(&mut self) -> u16 {
        self.step();
        self.swapped()
    }
}
/// `$00:$1DFB`: B / A as (quotient, remainder). A zero divisor yields $FF.
pub fn div8(dividend: u8, divisor: u8) -> (u8, u8) {
    let (mut b, mut a) = (dividend, 0u8);
    for _ in 0..8 {
        let into = b >> 7;
        b <<= 1;
        let carry = a >> 7;
        a = (a << 1) | into;
        if carry != 0 || a >= divisor {
            a = a.wrapping_sub(divisor);
            b |= 1;
        }
    }
    (b, a)
}
impl Default for Rng {
    fn default() -> Self {
        let mut bytes = [0; 4];
        use std::io::Read;
        let seed = if std::fs::File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut bytes))
            .is_ok()
        {
            u32::from_ne_bytes(bytes)
        } else {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .subsec_nanos()
        };
        Self::seeded(seed)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_sequence() {
        let mut r = Rng::seeded(5489);
        assert_eq!(
            [r.next_u32(), r.next_u32(), r.next_u32()],
            [3499211612, 581869302, 3890346734]
        );
    }
    #[test]
    fn rom_generator_and_divider() {
        let mut r = RomRng { state: 0 };
        assert_eq!(r.next_high(), 0x13);
        assert_eq!(r.state, 0x1357);
        assert_eq!(r.swapped(), 0x5713);
        for n in 0..=255u8 {
            for d in 1..=255u8 {
                assert_eq!(div8(n, d), (n / d, n % d));
            }
        }
        assert_eq!(div8(7, 0).0, 0xff);
    }
    #[test]
    fn ranges() {
        let mut r = Rng::seeded(3);
        for _ in 0..10000 {
            assert!((-3..=3).contains(&r.range(-3, 3)));
            assert_eq!(r.range(5, 5), 5);
        }
    }
}
