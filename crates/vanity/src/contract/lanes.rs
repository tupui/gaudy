//! Four second blocks of the contract id's SHA-256 at once, one per 32-bit
//! lane. They differ only in the counter, the salt's last word: lane `i`
//! holds `counter + i`.
//!
//! Everything else in the block is fixed between reseeds, so [`Plan`] runs
//! once what comes before the counter: the rounds before its word (11 of 64
//! for an account deployer, whose counter is word 11; 10 for a contract,
//! word 10) and the schedule words that never read it. A lane then pays
//! for the remaining rounds and the schedule words the counter reaches.
//!
//! The lanes are SIMD128 in the browser, where SHA-256 has no hardware
//! instructions. Elsewhere they are a plain array, which the walker's tests
//! run against `sha2`; the native walker uses the CPU's SHA instructions.

use v::V;

/// Counters per [`Plan::run`].
pub const LANES: usize = 4;

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98,
    0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
    0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8,
    0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
    0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819,
    0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
    0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
    0xc67178f2,
];

/// Which schedule words depend on word `at`, the counter.
const fn reach(at: usize) -> [bool; 64] {
    let mut dep = [false; 64];
    dep[at] = true;
    let mut t = 16;
    while t < 64 {
        dep[t] = dep[t - 2] || dep[t - 7] || dep[t - 15] || dep[t - 16];
        t += 1;
    }
    dep
}

/// The block's fixed part, run as far as it goes without the counter.
pub struct Plan {
    /// The state after block 1, added back at the end.
    mid: [u32; 8],
    /// The state after the rounds before the counter's word.
    state: [u32; 8],
    /// Each schedule word if it never reads the counter, else the sum of
    /// its terms that don't.
    w: [u32; 64],
    /// The counter's word: 10 or 11.
    at: usize,
}

impl Plan {
    /// `block` is the second block with the counter's word zero; `at` is its
    /// index, 10 or 11.
    pub fn new(mid: [u32; 8], block: &[u8; 64], at: usize) -> Self {
        assert!(at == 10 || at == 11, "the counter is word 10 or 11");
        let dep = reach(at);
        let mut w = [0u32; 64];
        for (t, word) in block.chunks_exact(4).enumerate() {
            w[t] = u32::from_be_bytes(word.try_into().expect("4 bytes"));
        }
        w[at] = 0;
        for t in 16..64 {
            let terms = [
                (t - 2, small_sigma1(w[t - 2])),
                (t - 7, w[t - 7]),
                (t - 15, small_sigma0(w[t - 15])),
                (t - 16, w[t - 16]),
            ];
            w[t] = terms
                .iter()
                .filter(|(from, _)| !dep[*from])
                .fold(0u32, |sum, (_, term)| sum.wrapping_add(*term));
        }
        let mut s = mid;
        for t in 0..at {
            round1(&mut s, K[t].wrapping_add(w[t]));
        }
        Self { mid, state: s, w, at }
    }

    /// The final states, lane `i` for counter `counter + i`.
    #[inline(always)]
    pub fn run(&self, counter: u32) -> States {
        match self.at {
            10 => self.run_at::<10>(counter),
            _ => self.run_at::<11>(counter),
        }
    }

    #[inline(always)]
    fn run_at<const AT: usize>(&self, counter: u32) -> States {
        let dep = const { reach(AT) };
        let mut w = [V::splat(0); 64];
        w[AT] = V::splat(counter).add(V::new(core::array::from_fn(|i| i as u32)));
        macro_rules! schedule {
            ($($t:literal)*) => {$(
                if dep[$t] {
                    let mut x = V::splat(self.w[$t]);
                    if dep[$t - 2] { x = x.add(big(w[$t - 2], 17, 19, 10)); }
                    if dep[$t - 7] { x = x.add(w[$t - 7]); }
                    if dep[$t - 15] { x = x.add(big(w[$t - 15], 7, 18, 3)); }
                    if dep[$t - 16] { x = x.add(w[$t - 16]); }
                    w[$t] = x;
                }
            )*};
        }
        schedule!(16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38 39
                  40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63);
        let mut s = self.state.map(V::splat);
        macro_rules! rounds {
            ($($t:literal)*) => {$(
                if $t >= AT {
                    let wk = if dep[$t] {
                        w[$t].add(V::splat(K[$t]))
                    } else {
                        V::splat(self.w[$t].wrapping_add(K[$t]))
                    };
                    round(&mut s, wk);
                }
            )*};
        }
        rounds!(10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37
                38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63);
        States(core::array::from_fn(|i| s[i].add(V::splat(self.mid[i]))))
    }
}

/// The hashes of one [`Plan::run`], one per lane. The kernel reads a word of
/// all of them to filter, and the whole of the few that pass.
pub struct States([V; 8]);

impl States {
    /// Word `i` of each hash.
    #[inline(always)]
    pub fn word(&self, i: usize) -> [u32; LANES] {
        self.0[i].to_array()
    }

    /// The whole hash of one lane.
    pub fn lane(&self, lane: usize) -> [u32; 8] {
        self.0.map(|word| word.to_array()[lane])
    }
}

/// One round on four lanes; `wk` is `K[t] + W[t]`.
#[inline(always)]
fn round(s: &mut [V; 8], wk: V) {
    let [a, b, c, d, e, f, g, h] = *s;
    let t1 = h.add(rotations(e, 6, 11, 25)).add(V::select(f, g, e)).add(wk);
    // Majority: b where a and c differ, else a (= c).
    let t2 = rotations(a, 2, 13, 22).add(V::select(b, a, a.xor(c)));
    *s = [t1.add(t2), a, b, c, d.add(t1), e, f, g];
}

/// `rotr(x, i) ^ rotr(x, j) ^ rotr(x, k)`: Σ0 and Σ1.
#[inline(always)]
fn rotations(x: V, i: u32, j: u32, k: u32) -> V {
    x.rotr(i).xor(x.rotr(j)).xor(x.rotr(k))
}

/// `rotr(x, i) ^ rotr(x, j) ^ (x >> k)`: σ0 and σ1.
#[inline(always)]
fn big(x: V, i: u32, j: u32, k: u32) -> V {
    x.rotr(i).xor(x.rotr(j)).xor(x.shr(k))
}

fn small_sigma0(x: u32) -> u32 {
    x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3)
}

fn small_sigma1(x: u32) -> u32 {
    x.rotate_right(17) ^ x.rotate_right(19) ^ (x >> 10)
}

/// One scalar round, for the plan.
fn round1(s: &mut [u32; 8], wk: u32) {
    let [a, b, c, d, e, f, g, h] = *s;
    let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
    let t1 = h.wrapping_add(s1).wrapping_add((e & f) ^ (!e & g)).wrapping_add(wk);
    let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
    let t2 = s0.wrapping_add((a & b) ^ (a & c) ^ (b & c));
    *s = [t1.wrapping_add(t2), a, b, c, d.wrapping_add(t1), e, f, g];
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
mod v {
    use core::arch::wasm32::*;

    use super::LANES;

    #[derive(Clone, Copy)]
    pub struct V(v128);

    impl V {
        #[inline(always)]
        pub fn splat(x: u32) -> Self {
            Self(u32x4_splat(x))
        }
        #[inline(always)]
        pub fn new(x: [u32; LANES]) -> Self {
            Self(u32x4(x[0], x[1], x[2], x[3]))
        }
        #[inline(always)]
        pub fn to_array(self) -> [u32; LANES] {
            [
                u32x4_extract_lane::<0>(self.0),
                u32x4_extract_lane::<1>(self.0),
                u32x4_extract_lane::<2>(self.0),
                u32x4_extract_lane::<3>(self.0),
            ]
        }
        #[inline(always)]
        pub fn add(self, o: Self) -> Self {
            Self(u32x4_add(self.0, o.0))
        }
        #[inline(always)]
        pub fn xor(self, o: Self) -> Self {
            Self(v128_xor(self.0, o.0))
        }
        #[inline(always)]
        pub fn shr(self, n: u32) -> Self {
            Self(u32x4_shr(self.0, n))
        }
        #[inline(always)]
        pub fn rotr(self, n: u32) -> Self {
            Self(v128_or(u32x4_shr(self.0, n), u32x4_shl(self.0, 32 - n)))
        }
        /// `a` where `mask` is set, else `b`.
        #[inline(always)]
        pub fn select(a: Self, b: Self, mask: Self) -> Self {
            Self(v128_bitselect(a.0, b.0, mask.0))
        }
    }
}

#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
mod v {
    use super::LANES;

    #[derive(Clone, Copy)]
    pub struct V([u32; LANES]);

    impl V {
        #[inline(always)]
        fn map(self, f: impl Fn(u32) -> u32) -> Self {
            Self(self.0.map(f))
        }
        #[inline(always)]
        fn zip(self, o: Self, f: impl Fn(u32, u32) -> u32) -> Self {
            Self(core::array::from_fn(|i| f(self.0[i], o.0[i])))
        }
        #[inline(always)]
        pub fn splat(x: u32) -> Self {
            Self([x; LANES])
        }
        #[inline(always)]
        pub fn new(x: [u32; LANES]) -> Self {
            Self(x)
        }
        #[inline(always)]
        pub fn to_array(self) -> [u32; LANES] {
            self.0
        }
        #[inline(always)]
        pub fn add(self, o: Self) -> Self {
            self.zip(o, u32::wrapping_add)
        }
        #[inline(always)]
        pub fn xor(self, o: Self) -> Self {
            self.zip(o, |a, b| a ^ b)
        }
        #[inline(always)]
        pub fn shr(self, n: u32) -> Self {
            self.map(|x| x >> n)
        }
        #[inline(always)]
        pub fn rotr(self, n: u32) -> Self {
            self.map(|x| x.rotate_right(n))
        }
        /// `a` where `mask` is set, else `b`.
        #[inline(always)]
        pub fn select(a: Self, b: Self, mask: Self) -> Self {
            Self(core::array::from_fn(|i| (a.0[i] & mask.0[i]) | (b.0[i] & !mask.0[i])))
        }
    }
}
