//! GF(2^255 - 19) on fiat-crypto's verified limbs: five 64-bit limbs by
//! default, or ten 32-bit limbs with the `field32` feature. WebAssembly has
//! no 64×64→128 multiply, so the 32-bit form may be faster there.
//!
//! `Tight` is a reduced element, `Loose` the result of an add or sub that
//! can feed a multiplication directly, without a carry.

use fiat::{
    fiat_25519_add, fiat_25519_carry, fiat_25519_carry_mul, fiat_25519_carry_square, fiat_25519_from_bytes,
    fiat_25519_loose_field_element, fiat_25519_opp, fiat_25519_relax, fiat_25519_sub, fiat_25519_tight_field_element,
    fiat_25519_to_bytes,
};
#[cfg(feature = "field32")]
use fiat_crypto::curve25519_32 as fiat;
#[cfg(not(feature = "field32"))]
use fiat_crypto::curve25519_64 as fiat;

#[cfg(feature = "field32")]
const LIMBS: usize = 10;
#[cfg(not(feature = "field32"))]
const LIMBS: usize = 5;

pub type Tight = fiat_25519_tight_field_element;
pub type Loose = fiat_25519_loose_field_element;

pub const ZERO: Tight = fiat_25519_tight_field_element([0; LIMBS]);
pub const ONE: Tight = {
    let mut limbs = [0; LIMBS];
    limbs[0] = 1;
    fiat_25519_tight_field_element(limbs)
};
pub const LOOSE_ZERO: Loose = fiat_25519_loose_field_element([0; LIMBS]);

#[inline(always)]
pub fn relax(a: &Tight) -> Loose {
    let mut out = LOOSE_ZERO;
    fiat_25519_relax(&mut out, a);
    out
}

#[inline(always)]
pub fn mul(a: &Loose, b: &Loose) -> Tight {
    let mut out = ZERO;
    fiat_25519_carry_mul(&mut out, a, b);
    out
}

/// Tight times tight.
#[inline(always)]
pub fn mul_t(a: &Tight, b: &Tight) -> Tight {
    mul(&relax(a), &relax(b))
}

#[inline(always)]
pub fn sqr(a: &Tight) -> Tight {
    let mut out = ZERO;
    fiat_25519_carry_square(&mut out, &relax(a));
    out
}

#[inline(always)]
pub fn add(a: &Tight, b: &Tight) -> Loose {
    let mut out = LOOSE_ZERO;
    fiat_25519_add(&mut out, a, b);
    out
}

#[inline(always)]
pub fn sub(a: &Tight, b: &Tight) -> Loose {
    let mut out = LOOSE_ZERO;
    fiat_25519_sub(&mut out, a, b);
    out
}

#[inline(always)]
pub fn carry(a: &Loose) -> Tight {
    let mut out = ZERO;
    fiat_25519_carry(&mut out, a);
    out
}

pub fn neg(a: &Tight) -> Tight {
    let mut out = LOOSE_ZERO;
    fiat_25519_opp(&mut out, a);
    carry(&out)
}

#[inline(always)]
pub fn to_bytes(a: &Tight) -> [u8; 32] {
    let mut out = [0u8; 32];
    fiat_25519_to_bytes(&mut out, a);
    out
}

/// From 32 little-endian bytes; bit 255 must be clear.
pub fn from_bytes(bytes: &[u8; 32]) -> Tight {
    let mut out = ZERO;
    fiat_25519_from_bytes(&mut out, bytes);
    out
}

pub fn from_u64(v: u64) -> Tight {
    let mut bytes = [0u8; 32];
    bytes[..8].copy_from_slice(&v.to_le_bytes());
    from_bytes(&bytes)
}

fn sqr_n(a: &Tight, n: u32) -> Tight {
    let mut out = *a;
    for _ in 0..n {
        out = sqr(&out);
    }
    out
}

/// `(z^(2^250 - 1), z^11)`, the shared head of both exponent chains.
fn chain(z: &Tight) -> (Tight, Tight) {
    let t0 = sqr(z);
    let t1 = mul_t(z, &sqr(&sqr(&t0))); // z^9
    let t0 = mul_t(&t0, &t1); // z^11
    let t1 = mul_t(&t1, &sqr(&t0)); // 2^5 - 1
    let t1 = mul_t(&sqr_n(&t1, 5), &t1); // 2^10 - 1
    let t2 = mul_t(&sqr_n(&t1, 10), &t1); // 2^20 - 1
    let t2 = mul_t(&sqr_n(&t2, 20), &t2); // 2^40 - 1
    let t1 = mul_t(&sqr_n(&t2, 10), &t1); // 2^50 - 1
    let t2 = mul_t(&sqr_n(&t1, 50), &t1); // 2^100 - 1
    let t2 = mul_t(&sqr_n(&t2, 100), &t2); // 2^200 - 1
    let t1 = mul_t(&sqr_n(&t2, 50), &t1); // 2^250 - 1
    (t1, t0)
}

/// `z^(p-2)`; zero maps to zero.
pub fn invert(z: &Tight) -> Tight {
    let (t, z11) = chain(z);
    mul_t(&sqr_n(&t, 5), &z11)
}

/// `z^((p-5)/8) = z^(2^252 - 3)`.
pub fn pow22523(z: &Tight) -> Tight {
    let (t, _) = chain(z);
    mul_t(&sqr_n(&t, 2), z)
}

/// `sqrt(-1) = 2^((p-1)/4)`.
pub fn sqrt_m1() -> Tight {
    // (p-1)/4 = 2^253 - 5 = 250 one bits followed by 011.
    let two = from_u64(2);
    let mut acc = ONE;
    let mut bits = vec![true; 250];
    bits.extend([false, true, true]);
    for bit in bits {
        acc = sqr(&acc);
        if bit {
            acc = mul_t(&acc, &two);
        }
    }
    acc
}

pub fn is_odd(a: &Tight) -> bool {
    to_bytes(a)[0] & 1 == 1
}

pub fn is_zero(a: &Tight) -> bool {
    to_bytes(a) == [0; 32]
}

pub fn eq(a: &Tight, b: &Tight) -> bool {
    to_bytes(a) == to_bytes(b)
}
