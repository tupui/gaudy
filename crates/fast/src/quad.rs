//! Four field elements at once, lane by lane: the batch runs the pairs of
//! four table points side by side.
//!
//! With 64-bit limbs a quad is four fiat elements, and the CPU overlaps
//! their products. With 32-bit limbs (`field32`, the browser) it is limb-
//! sliced: limb `i` of all four lanes shares one 128-bit vector, and SIMD128
//! forms the 32×32→64 products two lanes at a time (`u64x2_extmul_*`),
//! where scalar WebAssembly pays one `i64.mul` each. The product is ref10's,
//! in fiat's radix 2^25.5 and bounds, so a lane converts to and from fiat's
//! elements as is; without SIMD128 the vectors are plain arrays, which is
//! how the native tests check it (`make test` runs the kernel's tests with
//! `field32`; `make wasm-check` checks the SIMD128 build).
//!
//! [`low32`] is the part of a product a filter reads. It takes the product
//! as reduced below `p`, which fails only for a value below 19 that stands
//! as itself plus `p`: the identity's `y = 1`, and no key a walk can sell.

pub use imp::*;

#[cfg(not(feature = "field32"))]
mod imp {
    use crate::field::{self, Loose, Tight};

    #[derive(Clone, Copy)]
    pub struct Quad([Tight; 4]);

    #[derive(Clone, Copy)]
    pub struct QuadLoose([Loose; 4]);

    impl Quad {
        #[inline(always)]
        pub fn new(lanes: [Tight; 4]) -> Self {
            Self(lanes)
        }
        #[inline(always)]
        pub fn lanes(&self) -> [Tight; 4] {
            self.0
        }
    }

    /// `[f(0), f(1), f(2), f(3)]`, written out so the four overlap.
    macro_rules! lanes {
        ($i:ident => $e:expr) => {
            [
                {
                    let $i = 0;
                    $e
                },
                {
                    let $i = 1;
                    $e
                },
                {
                    let $i = 2;
                    $e
                },
                {
                    let $i = 3;
                    $e
                },
            ]
        };
    }

    #[inline(always)]
    pub fn relax(a: &Quad) -> QuadLoose {
        QuadLoose(lanes!(i => field::relax(&a.0[i])))
    }

    #[inline(always)]
    pub fn mul(a: &QuadLoose, b: &QuadLoose) -> Quad {
        Quad(lanes!(i => field::mul(&a.0[i], &b.0[i])))
    }

    /// The low 32 bits of each lane's `a·b`, canonical, from 15 of its 25
    /// limb products: column 0, whose low 32 bits are enough, and columns 3
    /// and 4, for what comes back into it from the top. The carry column 2
    /// leaves out changes that once in about 2^42.
    #[inline(always)]
    pub fn low32(a: &QuadLoose, b: &QuadLoose) -> [u32; 4] {
        lanes!(i => {
            let (f, g) = (&a.0[i].0, &b.0[i].0);
            let wide = |x: u64, y: u64| x as u128 * y as u128;
            let h0 = f[0].wrapping_mul(g[0]).wrapping_add(
                f[1].wrapping_mul(g[4])
                    .wrapping_add(f[2].wrapping_mul(g[3]))
                    .wrapping_add(f[3].wrapping_mul(g[2]))
                    .wrapping_add(f[4].wrapping_mul(g[1]))
                    .wrapping_mul(19),
            );
            let h3 = wide(f[0], g[3]) + wide(f[1], g[2]) + wide(f[2], g[1]) + wide(f[3], g[0]) + wide(f[4], 19 * g[4]);
            let h4 = wide(f[0], g[4]) + wide(f[1], g[3]) + wide(f[2], g[2]) + wide(f[3], g[1]) + wide(f[4], g[0]);
            let top = ((h4 + (h3 >> 51)) >> 51) as u64;
            h0.wrapping_add(top.wrapping_mul(19)) as u32
        })
    }

    #[inline(always)]
    pub fn add(a: &Quad, b: &Quad) -> QuadLoose {
        QuadLoose(lanes!(i => field::add(&a.0[i], &b.0[i])))
    }

    #[inline(always)]
    pub fn sub(a: &Quad, b: &Quad) -> QuadLoose {
        QuadLoose(lanes!(i => field::sub(&a.0[i], &b.0[i])))
    }
}

#[cfg(feature = "field32")]
mod imp {
    use super::lanes::{V, W};

    /// `[e(0), …, e(9)]` with `i` bound to each limb index as a constant.
    macro_rules! limbs {
        ($i:ident => $e:expr) => {
            limbs!(@ $i => $e; 0 1 2 3 4 5 6 7 8 9)
        };
        (@ $i:ident => $e:expr; $($k:literal)*) => {
            [$({ let $i = $k; $e }),*]
        };
    }
    use crate::field::Tight;
    use fiat_crypto::curve25519_32::fiat_25519_tight_field_element;

    /// Limb `i` of the four lanes in vector `i`. Tight: fiat's tight bounds.
    #[derive(Clone, Copy)]
    pub struct Quad([V; 10]);

    /// The same, with fiat's loose bounds: a sum or difference of tights.
    #[derive(Clone, Copy)]
    pub struct QuadLoose([V; 10]);

    const M26: u32 = (1 << 26) - 1;
    const M25: u32 = (1 << 25) - 1;

    /// `2p` in the radix, what [`sub`] adds before it subtracts: as fiat's sub.
    const TWO_P: [u32; 10] = [
        0x7ffffda, 0x3fffffe, 0x7fffffe, 0x3fffffe, 0x7fffffe, 0x3fffffe, 0x7fffffe, 0x3fffffe, 0x7fffffe, 0x3fffffe,
    ];

    impl Quad {
        #[inline(always)]
        pub fn new(lanes: [Tight; 4]) -> Self {
            let [a, b, c, d] = lanes;
            Self(limbs!(i => V::new([a.0[i], b.0[i], c.0[i], d.0[i]])))
        }
        #[inline(always)]
        pub fn lanes(&self) -> [Tight; 4] {
            let limbs = limbs!(i => self.0[i].to_array());
            [0, 1, 2, 3].map(|l| fiat_25519_tight_field_element(limbs!(i => limbs[i][l])))
        }
    }

    #[inline(always)]
    pub fn relax(a: &Quad) -> QuadLoose {
        QuadLoose(a.0)
    }

    #[inline(always)]
    pub fn add(a: &Quad, b: &Quad) -> QuadLoose {
        QuadLoose(limbs!(i => a.0[i].add(b.0[i])))
    }

    /// `2p` is added first, so no limb goes below zero.
    #[inline(always)]
    pub fn sub(a: &Quad, b: &Quad) -> QuadLoose {
        QuadLoose(limbs!(i => a.0[i].add(V::splat(TWO_P[i])).sub(b.0[i])))
    }

    /// Four products in ref10's order: `f_i·g_j` lands in limb `i + j`, twice
    /// when both are odd (their weights overshoot by one bit), and 19 times
    /// past limb 9 (2^255 = 19). Loose inputs keep every sum below 2^63.
    ///
    /// Written out term by term: every index is a constant, so the limbs
    /// stay in registers (as loops, LLVM keeps them in memory). Kept out of
    /// line: inlined at each of its uses, the batch grows too large for the
    /// browsers' JITs, and V8 runs it 15% slower, JavaScriptCore 35%.
    #[inline(never)]
    pub fn mul(a: &QuadLoose, b: &QuadLoose) -> Quad {
        let (f, g) = (a.0, b.0);
        let nineteen = V::splat(19);
        let mut lo = [W::ZERO; 10];
        let mut hi = [W::ZERO; 10];
        macro_rules! terms {
            ($($i:literal)*) => {$( terms!(@row $i; 0 1 2 3 4 5 6 7 8 9); )*};
            (@row $i:literal; $($j:literal)*) => {$({
                let fi = if $i % 2 == 1 && $j % 2 == 1 { f[$i].shl(1) } else { f[$i] };
                let gj = if $i + $j < 10 { g[$j] } else { g[$j].mul(nineteen) };
                let k = ($i + $j) % 10;
                lo[k] = lo[k].add(W::mul_low(fi, gj));
                hi[k] = hi[k].add(W::mul_high(fi, gj));
            })*};
        }
        terms!(0 1 2 3 4 5 6 7 8 9);
        let (lo, hi) = (carry(lo), carry(hi));
        macro_rules! pack {
            ($($k:literal)*) => { [$( V::pack(lo[$k], hi[$k]) ),*] };
        }
        Quad(pack!(0 1 2 3 4 5 6 7 8 9))
    }

    /// The low 32 bits of each lane's `a·b`, canonical, from 40 of its 100
    /// limb products: columns 0 and 1, whose low bits are enough and which
    /// four lanes multiply at once, and columns 8 and 9, for what comes back
    /// into column 0 from the top. The carry column 7 leaves out changes that
    /// once in about 2^18: such a key is missed. Out of line, as [`mul`].
    #[inline(never)]
    pub fn low32(a: &QuadLoose, b: &QuadLoose) -> [u32; 4] {
        let (f, g) = (a.0, b.0);
        let nineteen = V::splat(19);
        let (mut h0, mut h1) = (V::splat(0), V::splat(0));
        let mut lo = [W::ZERO; 2];
        let mut hi = [W::ZERO; 2];
        macro_rules! terms {
            ($($i:literal)*) => {$( terms!(@row $i; 0 1 2 3 4 5 6 7 8 9); )*};
            (@row $i:literal; $($j:literal)*) => {$({
                let k = ($i + $j) % 10;
                if !(2..=7).contains(&k) {
                    let fi = if $i % 2 == 1 && $j % 2 == 1 { f[$i].shl(1) } else { f[$i] };
                    let gj = if $i + $j < 10 { g[$j] } else { g[$j].mul(nineteen) };
                    match k {
                        0 => h0 = h0.add(fi.mul(gj)),
                        1 => h1 = h1.add(fi.mul(gj)),
                        _ => {
                            lo[k % 2] = lo[k % 2].add(W::mul_low(fi, gj));
                            hi[k % 2] = hi[k % 2].add(W::mul_high(fi, gj));
                        }
                    }
                }
            })*};
        }
        terms!(0 1 2 3 4 5 6 7 8 9);
        let top = |h: [W; 2]| h[1].add(h[0].shr(26)).shr(25);
        let top = V::pack(top(lo), top(hi));
        h0.add(top.mul(nineteen)).add(h1.shl(26)).to_array()
    }

    /// Limbs 0 to 9 carried into the next, 9 back into 0 times 19, and 0
    /// once more: every limb within its 26 or 25 bits but limb 1, which may
    /// hold 2^17 more.
    #[inline(always)]
    fn carry(mut h: [W; 10]) -> [W; 10] {
        let (m26, m25) = (W::splat(M26 as u64), W::splat(M25 as u64));
        macro_rules! step {
            ($($i:literal)*) => {$({
                let (bits, mask) = if $i % 2 == 0 { (26, m26) } else { (25, m25) };
                let c = h[$i].shr(bits);
                h[$i] = h[$i].and(mask);
                h[$i + 1] = h[$i + 1].add(c);
            })*};
        }
        step!(0 1 2 3 4 5 6 7 8);
        let c = h[9].shr(25);
        h[9] = h[9].and(m25);
        h[0] = h[0].add(c.shl(4).add(c.shl(1)).add(c));
        let c = h[0].shr(26);
        h[0] = h[0].and(m26);
        h[1] = h[1].add(c);
        h
    }
}

/// `V`: four `u32` lanes. `W`: two `u64` lanes.
#[cfg(all(feature = "field32", target_arch = "wasm32", target_feature = "simd128"))]
mod lanes {
    use core::arch::wasm32::*;

    #[derive(Clone, Copy)]
    pub struct V(v128);

    #[derive(Clone, Copy)]
    pub struct W(v128);

    impl V {
        #[inline(always)]
        pub fn splat(x: u32) -> Self {
            Self(u32x4_splat(x))
        }
        #[inline(always)]
        pub fn new(x: [u32; 4]) -> Self {
            Self(u32x4(x[0], x[1], x[2], x[3]))
        }
        #[inline(always)]
        pub fn to_array(self) -> [u32; 4] {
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
        pub fn mul(self, o: Self) -> Self {
            Self(u32x4_mul(self.0, o.0))
        }
        #[inline(always)]
        pub fn shl(self, n: u32) -> Self {
            Self(u32x4_shl(self.0, n))
        }
        #[inline(always)]
        pub fn sub(self, o: Self) -> Self {
            Self(u32x4_sub(self.0, o.0))
        }
        /// The low halves of `lo`'s and `hi`'s lanes.
        #[inline(always)]
        pub fn pack(lo: W, hi: W) -> Self {
            Self(u32x4_shuffle::<0, 2, 4, 6>(lo.0, hi.0))
        }
    }

    impl W {
        pub const ZERO: W = W(u64x2(0, 0));
        #[inline(always)]
        pub fn splat(x: u64) -> Self {
            Self(u64x2_splat(x))
        }
        #[inline(always)]
        pub fn add(self, o: Self) -> Self {
            Self(u64x2_add(self.0, o.0))
        }
        #[inline(always)]
        pub fn and(self, o: Self) -> Self {
            Self(v128_and(self.0, o.0))
        }
        #[inline(always)]
        pub fn shr(self, n: u32) -> Self {
            Self(u64x2_shr(self.0, n))
        }
        #[inline(always)]
        pub fn shl(self, n: u32) -> Self {
            Self(u64x2_shl(self.0, n))
        }
        /// Lanes 0 and 1 of `a` times those of `b`, to 64 bits.
        #[inline(always)]
        pub fn mul_low(a: V, b: V) -> Self {
            Self(u64x2_extmul_low_u32x4(a.0, b.0))
        }
        /// Lanes 2 and 3.
        #[inline(always)]
        pub fn mul_high(a: V, b: V) -> Self {
            Self(u64x2_extmul_high_u32x4(a.0, b.0))
        }
    }
}

#[cfg(all(feature = "field32", not(all(target_arch = "wasm32", target_feature = "simd128"))))]
mod lanes {
    #[derive(Clone, Copy)]
    pub struct V([u32; 4]);

    #[derive(Clone, Copy)]
    pub struct W([u64; 2]);

    impl V {
        #[inline(always)]
        pub fn splat(x: u32) -> Self {
            Self([x; 4])
        }
        #[inline(always)]
        pub fn new(x: [u32; 4]) -> Self {
            Self(x)
        }
        #[inline(always)]
        pub fn to_array(self) -> [u32; 4] {
            self.0
        }
        #[inline(always)]
        pub fn add(self, o: Self) -> Self {
            Self(core::array::from_fn(|i| self.0[i].wrapping_add(o.0[i])))
        }
        #[inline(always)]
        pub fn mul(self, o: Self) -> Self {
            Self(core::array::from_fn(|i| self.0[i].wrapping_mul(o.0[i])))
        }
        #[inline(always)]
        pub fn shl(self, n: u32) -> Self {
            Self(self.0.map(|x| x << n))
        }
        #[inline(always)]
        pub fn sub(self, o: Self) -> Self {
            Self(core::array::from_fn(|i| self.0[i].wrapping_sub(o.0[i])))
        }
        #[inline(always)]
        pub fn pack(lo: W, hi: W) -> Self {
            Self([lo.0[0] as u32, lo.0[1] as u32, hi.0[0] as u32, hi.0[1] as u32])
        }
    }

    impl W {
        pub const ZERO: W = W([0; 2]);
        #[inline(always)]
        pub fn splat(x: u64) -> Self {
            Self([x; 2])
        }
        #[inline(always)]
        pub fn add(self, o: Self) -> Self {
            Self([self.0[0].wrapping_add(o.0[0]), self.0[1].wrapping_add(o.0[1])])
        }
        #[inline(always)]
        pub fn and(self, o: Self) -> Self {
            Self([self.0[0] & o.0[0], self.0[1] & o.0[1]])
        }
        #[inline(always)]
        pub fn shr(self, n: u32) -> Self {
            Self(self.0.map(|x| x >> n))
        }
        #[inline(always)]
        pub fn shl(self, n: u32) -> Self {
            Self(self.0.map(|x| x << n))
        }
        #[inline(always)]
        pub fn mul_low(a: V, b: V) -> Self {
            Self([a.0[0] as u64 * b.0[0] as u64, a.0[1] as u64 * b.0[1] as u64])
        }
        #[inline(always)]
        pub fn mul_high(a: V, b: V) -> Self {
            Self([a.0[2] as u64 * b.0[2] as u64, a.0[3] as u64 * b.0[3] as u64])
        }
    }
}
