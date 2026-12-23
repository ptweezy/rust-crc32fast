use crate::table::CRC32_TABLE;

/// An array of `$len` zeros with entry `$i` set to `$entry` from `$from` on, at compile time.
macro_rules! table {
    ($len:expr, $i:ident from $from:literal => $entry:expr) => {{
        let (mut t, mut $i) = ([0; $len], $from);
        while $i < $len {
            t[$i] = $entry;
            $i += 1;
        }
        t
    }};
}

/// x^(8 * (i - 20)) modulo p(x), reflected. Each takes one lookup from the last. With the dozens of
/// multiplies that `fold_keys` does for each, the crate would compile for seconds.
const POWERS: [u32; 1048] = powers(take_back(1 << 31, 8 * 20));

/// The keys that fold a vector over `n` bytes, from -16 to 1023: `fold_keys(8 * n)` as one value.
pub const fn over(n: isize) -> u128 {
    let (low, high) = (POWERS[(n + 24) as usize], POWERS[(n + 16) as usize]);
    (high as u128) << 65 | (low as u128) << 1
}

/// `ZEROS[n]` is the CRC of `n` zeros.
pub const ZEROS: [u32; 129] = {
    let states: [u32; 129] = powers(!0);
    table!(129, n from 0 => !states[n])
};

/// The CRC state `c`, then what each more zero byte makes of it.
const fn powers<const N: usize>(mut c: u32) -> [u32; N] {
    let (mut t, mut i) = ([0; N], 0);
    while i < N {
        t[i] = c;
        c = c >> 8 ^ CRC32_TABLE[0][(c & 0xFF) as usize];
        i += 1;
    }
    t
}

/// The CRC state `n` zero bits before `c`.
pub const fn take_back(mut c: u32, n: usize) -> u32 {
    let mut i = 0;
    while i < n {
        c = if c >> 31 == 1 {
            (c ^ 0xEDB8_8320) << 1 | 1
        } else {
            c << 1
        };
        i += 1;
    }
    c
}

/// A table that starts a cache line, which holds 64 bytes on x86 and 128 on Apple's CPUs. So where
/// the linker puts the table doesn't decide which loads from it straddle two lines or two memory
/// pages, which takes longer.
#[repr(align(128))]
pub struct Lines<T>(pub T);

impl<T> core::ops::Deref for Lines<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

/// `LATE[q]` is x^(128 q - 97) modulo p(x), reflected: times the CRC state, it is what the state
/// adds to the last of the `q` vectors of 128 bits after it. So a call that waits for the CRC of
/// the one before doesn't wait for every fold.
pub static LATE: [u32; 256] = {
    let (t, mut late) = (&CRC32_TABLE, [0; 256]);
    // x^31, then after 16 zero bytes for each next `q`.
    let (mut c, mut q) = (1u32, 1);
    while q < late.len() {
        late[q] = c;
        c = t[15][(c & 0xFF) as usize]
            ^ t[14][(c >> 8 & 0xFF) as usize]
            ^ t[13][(c >> 16 & 0xFF) as usize]
            ^ t[12][(c >> 24) as usize];
        q += 1;
    }
    late
};

/// Entry `n` is for fewer than 16 bytes at the top of a vector: which bytes of what `bytes_at_top`
/// loads go there, with an index that gives zero for the rest, then the keys that fold a vector
/// over `n` bytes. It loads the first 8 to `first`, 0 or 8, and the others to the other half.
pub const fn gather(first: usize) -> [[[u8; 16]; 2]; 16] {
    let mut rows = [[[0x80; 16], [0; 16]]; 16];
    let mut n = 1;
    while n < 16 {
        let mut i = 0;
        while i < n {
            let from = if i + 4 >= n && (n >= 4 || i + 1 == n) || n >= 8 && i >= n - 8 {
                // The last 4 bytes and those before them, or the last one.
                16 + i - n
            } else if n < 4 {
                // The first one, and the middle one.
                7 * i
            } else if n < 8 {
                8 + i
            } else {
                i
            };
            rows[n][0][16 - n + i] = ((from + first) % 16) as u8;
            i += 1;
        }
        rows[n][1] = over(n as isize).to_le_bytes();
        n += 1;
    }
    rows
}

/// Never called: rather than a panic, which would make every call of a kernel save registers.
#[cold]
#[inline(never)]
pub fn by_bytes(crc: u32, data: &[u8]) -> u32 {
    crate::baseline::update_fast_16(crc, data)
}

/// `by_bytes` for a new CRC, with the parameter of the functions that jump here: they move nothing
/// before their check of the length.
#[cold]
#[inline(never)]
pub fn new_by_bytes(data: &[u8]) -> u32 {
    crate::baseline::update_fast_16(0, data)
}
