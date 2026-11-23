//! The game's random numbers: the cartridge generator at `$00:$12D0`, shared
//! by the field (`Game::rom_rng`) and battles. Native rolls without a ROM
//! counterpart (ranges, shuffles) draw from the same state.
#![forbid(unsafe_code)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rng {
    rom: RomRng,
}
impl Rng {
    /// A fixed starting state (the ROM's `$C899:$C89A`) hashed from `seed`,
    /// so nearby seeds start far apart in the generator's sequence.
    pub fn seeded(seed: u32) -> Self {
        Self {
            rom: RomRng {
                state: (seed.wrapping_mul(0x9e37_79b1) >> 16) as u16,
            },
        }
    }
    pub fn rom(&self) -> RomRng {
        self.rom
    }
    pub fn set_rom(&mut self, rom: RomRng) {
        self.rom = rom;
    }
    /// The frame wait's idle step (`$00:$02DB`).
    pub fn idle_step(&mut self) {
        self.rom.step();
    }
    pub fn next_u32(&mut self) -> u32 {
        u32::from(self.word()) << 16 | u32::from(self.word())
    }
    /// `low..=high` from `word % span`: a native roll with no ROM counterpart.
    pub fn range(&mut self, low: i32, high: i32) -> i32 {
        assert!(low <= high);
        let span = (high as i64 - low as i64 + 1) as u64;
        let roll = if span <= 0x1_0000 {
            u64::from(self.word())
        } else {
            u64::from(self.next_u32())
        };
        (low as i64 + (roll % span) as i64) as i32
    }
    pub fn index(&mut self, len: usize) -> usize {
        assert!(len > 0);
        self.range(0, len as i32 - 1) as usize
    }
    /// The refreshed `$C899:$C89A` as the ROM's rolls read it: `$C899` in the
    /// low byte (`ld l,[C899]; ld h,[C89A]`).
    pub fn word(&mut self) -> u16 {
        self.rom.next_swapped()
    }
    /// The refreshed `$C899` (`$7F2C`, `$12D0`).
    pub fn byte(&mut self) -> u8 {
        self.rom.next_high()
    }
    pub fn shuffle<T>(&mut self, values: &mut [T]) {
        for i in (1..values.len()).rev() {
            let j = self.index(i + 1);
            values.swap(i, j);
        }
    }
    /// A starting state from the OS, standing in for the frame timing that
    /// seeds the cartridge's generator.
    pub fn from_entropy() -> Self {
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn draws_follow_the_cartridge_generator() {
        let mut r = Rng::seeded(0);
        let mut rom = r.rom();
        assert_eq!(r.byte(), rom.next_high());
        assert_eq!(r.word(), rom.next_swapped());
        assert_eq!(r.rom(), rom);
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
