//! The fast `G` kernel.
//!
//! A walker holds a center `P = s0·B` in affine coordinates and a table of
//! `T_j = j·B`. One batch looks at `P ± T_j` for `j = 1..=N` and at `P`
//! itself, all `2N + 1` of them from a single field inversion:
//!
//! ```text
//! y(P ± T_j) = (y0·y_j ± x0·x_j) / (1 ∓ c·dxy_j),   c = x0·y0, dxy_j = d·x_j·y_j
//! ```
//!
//! Affine addition on Ed25519 is complete, so no denominator is ever zero.
//! Only `y` is needed to test a prefix; `x` is computed for the sign bit when
//! the head matches. `x(P + T_j)` is divided by `1 + c·dxy_j`, which is the
//! `y` denominator of `P - T_j`, so its inverse is already in the batch.
//!
//! Per pair: 3 products, 6 for the batch inversion, 2 for the `y`s: 5.5 per
//! candidate. The next center `P + (2N+1)·B` rides in the same inversion.

mod field;

use curve25519_dalek::{edwards::EdwardsPoint, scalar::Scalar};
use field::{Loose, ONE, Tight, ZERO};
use vanity::grind::{Hit, Matcher, Secret, Walker};
use vanity::key::{self, VanityKey};
use vanity::layout::{self, Kind};

const RESEED_AFTER: u64 = 1 << 32;

/// An affine point with `d·x·y` precomputed.
#[derive(Clone, Copy)]
struct Entry {
    x: Tight,
    y: Tight,
    dxy: Tight,
}

fn curve_d() -> Tight {
    let num = field::neg(&field::from_u64(121665));
    field::mul_t(&num, &field::invert(&field::from_u64(121666)))
}

/// Decompresses a compressed Edwards point to affine `(x, y)`.
pub fn decompress(bytes: &[u8; 32]) -> Option<(Tight, Tight)> {
    let sign = bytes[31] >> 7 == 1;
    let mut yb = *bytes;
    yb[31] &= 0x7f;
    let y = field::from_bytes(&yb);
    let y2 = field::sqr(&y);
    let u = field::carry(&field::sub(&y2, &ONE));
    let v = field::carry(&field::add(&field::mul_t(&curve_d(), &y2), &ONE));
    let v3 = field::mul_t(&field::sqr(&v), &v);
    let v7 = field::mul_t(&field::sqr(&v3), &v);
    let mut x = field::mul_t(&field::mul_t(&u, &v3), &field::pow22523(&field::mul_t(&u, &v7)));
    let check = field::mul_t(&v, &field::sqr(&x));
    if !field::eq(&check, &u) {
        if !field::eq(&check, &field::neg(&u)) {
            return None;
        }
        x = field::mul_t(&x, &field::sqrt_m1());
    }
    if field::is_odd(&x) != sign {
        x = field::neg(&x);
    }
    Some((x, y))
}

/// `s·B` in affine coordinates, through dalek.
fn point_of(scalar: &Scalar) -> (Tight, Tight) {
    decompress(&EdwardsPoint::mul_base(scalar).compress().to_bytes()).expect("dalek emits valid points")
}

fn entry_of(scalar: &Scalar, d: &Tight) -> Entry {
    let (x, y) = point_of(scalar);
    Entry {
        x,
        y,
        dxy: field::mul_t(d, &field::mul_t(&x, &y)),
    }
}

pub struct FastWalker {
    half: usize,
    table: Vec<Entry>,
    /// `(2N+1)·B`, the stride between centers.
    stride: Entry,
    scalar: Scalar,
    x0: Tight,
    y0: Tight,
    walked: u64,
    nums: Vec<Loose>,
    dens: Vec<Loose>,
    prefix: Vec<Tight>,
}

impl FastWalker {
    pub fn new(half_batch: usize) -> Self {
        let scalar = key::random_scalar().expect("OS randomness");
        Self::starting_at(scalar, half_batch)
    }

    /// A walker whose first center is `scalar·B`, for tests.
    pub fn starting_at(scalar: Scalar, half_batch: usize) -> Self {
        let half = half_batch.max(1);
        let d = curve_d();
        let table = (1..=half as u64).map(|j| entry_of(&Scalar::from(j), &d)).collect();
        let stride = entry_of(&Scalar::from(2 * half as u64 + 1), &d);
        let (x0, y0) = point_of(&scalar);
        Self {
            half,
            table,
            stride,
            scalar,
            x0,
            y0,
            walked: 0,
            nums: vec![field::LOOSE_ZERO; 2 * half + 2],
            dens: vec![field::LOOSE_ZERO; 2 * half + 2],
            prefix: vec![ZERO; 2 * half + 2],
        }
    }

    fn reseed(&mut self) {
        let scalar = key::random_scalar().expect("OS randomness");
        (self.x0, self.y0) = point_of(&scalar);
        self.scalar = scalar;
        self.walked = 0;
    }

    /// Candidates per batch.
    pub fn batch_len(&self) -> usize {
        2 * self.half + 1
    }

    /// Every candidate of the next batch as `(scalar, compressed key)`,
    /// advancing the walk. For tests.
    pub fn keys_of_next_batch(&mut self) -> Vec<(Scalar, [u8; 32])> {
        let s0 = self.scalar;
        let mut out = Vec::with_capacity(self.batch_len());
        self.run(|_| true, |offset, key| out.push((offset_scalar(&s0, offset), key)));
        self.scalar += Scalar::from(self.batch_len() as u64);
        out
    }

    /// One batch. `want` sees the canonical `y` bytes of each candidate and
    /// says whether it is worth finishing; `emit` gets the offset from the
    /// center and the full compressed key of those that are.
    #[inline(always)]
    fn run(&mut self, mut want: impl FnMut(&[u8; 32]) -> bool, mut emit: impl FnMut(i64, [u8; 32])) {
        let n = self.half;
        let (x0, y0) = (self.x0, self.y0);
        let c = field::mul_t(&x0, &y0);

        let yb = field::to_bytes(&y0);
        if want(&yb) {
            emit(0, with_sign(yb, &x0));
        }

        let (x0l, y0l, cl) = (field::relax(&x0), field::relax(&y0), field::relax(&c));
        let mut acc = ONE;
        for (j, e) in self.table.iter().enumerate() {
            let a = field::mul(&y0l, &field::relax(&e.y));
            let b = field::mul(&x0l, &field::relax(&e.x));
            let t = field::mul(&cl, &field::relax(&e.dxy));
            self.nums[2 * j] = field::add(&a, &b);
            self.nums[2 * j + 1] = field::sub(&a, &b);
            let (dp, dm) = (field::sub(&ONE, &t), field::add(&ONE, &t));
            self.dens[2 * j] = dp;
            self.dens[2 * j + 1] = dm;
            acc = field::mul(&field::relax(&acc), &dp);
            self.prefix[2 * j] = acc;
            acc = field::mul(&field::relax(&acc), &dm);
            self.prefix[2 * j + 1] = acc;
        }
        // The next center: P + stride, denominators 1 - t (for y) and 1 + t (for x).
        let q = self.stride;
        let (qx, qy) = (field::relax(&q.x), field::relax(&q.y));
        let xnum = field::add(&field::mul(&x0l, &qy), &field::mul(&y0l, &qx));
        let ynum = field::add(&field::mul(&y0l, &qy), &field::mul(&x0l, &qx));
        let t = field::mul(&cl, &field::relax(&q.dxy));
        let (dy, dx) = (field::sub(&ONE, &t), field::add(&ONE, &t));
        self.dens[2 * n] = dy;
        self.dens[2 * n + 1] = dx;
        acc = field::mul(&field::relax(&acc), &dy);
        self.prefix[2 * n] = acc;
        acc = field::mul(&field::relax(&acc), &dx);
        self.prefix[2 * n + 1] = acc;

        let mut inv = field::invert(&acc);
        let inv_dx = field::mul(&field::relax(&self.prefix[2 * n]), &field::relax(&inv));
        inv = field::mul(&field::relax(&inv), &dx);
        let inv_dy = field::mul(&field::relax(&self.prefix[2 * n - 1]), &field::relax(&inv));
        inv = field::mul(&field::relax(&inv), &dy);
        self.x0 = field::mul(&xnum, &field::relax(&inv_dx));
        self.y0 = field::mul(&ynum, &field::relax(&inv_dy));

        for j in (0..n).rev() {
            // inverse of the y denominator of P - T_j+1, then of P + T_j+1
            let inv_m = field::mul(&field::relax(&self.prefix[2 * j]), &field::relax(&inv));
            let inv_after = field::mul(&field::relax(&inv), &self.dens[2 * j + 1]);
            let inv_p = if j > 0 {
                field::mul(&field::relax(&self.prefix[2 * j - 1]), &field::relax(&inv_after))
            } else {
                inv_after
            };
            inv = if j > 0 {
                field::mul(&field::relax(&inv_after), &self.dens[2 * j])
            } else {
                inv_after
            };

            let yp = field::to_bytes(&field::mul(&self.nums[2 * j], &field::relax(&inv_p)));
            let ym = field::to_bytes(&field::mul(&self.nums[2 * j + 1], &field::relax(&inv_m)));
            let (wp, wm) = (want(&yp), want(&ym));
            if wp || wm {
                let e = &self.table[j];
                let xy = field::mul(&x0l, &field::relax(&e.y));
                let yx = field::mul(&y0l, &field::relax(&e.x));
                let offset = j as i64 + 1;
                if wp {
                    let x = field::mul(&field::add(&xy, &yx), &field::relax(&inv_m));
                    emit(offset, with_sign(yp, &x));
                }
                if wm {
                    let x = field::mul(&field::sub(&xy, &yx), &field::relax(&inv_p));
                    emit(-offset, with_sign(ym, &x));
                }
            }
        }
    }
}

#[inline(always)]
fn with_sign(mut y: [u8; 32], x: &Tight) -> [u8; 32] {
    y[31] |= (field::is_odd(x) as u8) << 7;
    y
}

fn offset_scalar(s0: &Scalar, offset: i64) -> Scalar {
    if offset >= 0 {
        s0 + Scalar::from(offset as u64)
    } else {
        s0 - Scalar::from(offset.unsigned_abs())
    }
}

impl Walker for FastWalker {
    fn batch(&mut self, matcher: &dyn Matcher, hits: &mut Vec<Hit>) -> u64 {
        let s0 = self.scalar;
        let before = hits.len();
        self.run(
            |y| matcher.want(layout::head(Kind::Account, y), None),
            |offset, payload| {
                let address = layout::encode(Kind::Account, &payload);
                if let Some(found) = matcher.check(&address) {
                    let key = VanityKey::new(offset_scalar(&s0, offset)).expect("OS randomness");
                    hits.push(Hit {
                        kind: Kind::Account,
                        payload,
                        address: String::from_utf8(address.to_vec()).expect("ASCII"),
                        secret: Secret::Scalar(key),
                        found,
                    });
                }
            },
        );
        let tried = self.batch_len() as u64;
        self.scalar += Scalar::from(tried);
        self.walked += tried;
        if hits.len() > before || self.walked >= RESEED_AFTER {
            self.reseed();
        }
        tried
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vanity::grind::{Target, verify};
    use vanity::layout::Pattern;

    fn random_scalars(n: usize) -> Vec<Scalar> {
        (0..n).map(|_| key::random_scalar().unwrap()).collect()
    }

    #[test]
    fn decompression_round_trips_dalek() {
        let mut scalars = random_scalars(2000);
        scalars.push(Scalar::ONE);
        scalars.push(Scalar::from(2u64));
        for s in scalars {
            let bytes = key::public_of(&s);
            let (x, y) = decompress(&bytes).expect("on curve");
            assert_eq!(with_sign(field::to_bytes(&y), &x), bytes);
        }
        let base = curve25519_dalek::constants::ED25519_BASEPOINT_COMPRESSED.to_bytes();
        let (x, y) = decompress(&base).unwrap();
        assert_eq!(with_sign(field::to_bytes(&y), &x), base);
    }

    #[test]
    fn sqrt_minus_one_squares_to_minus_one() {
        let i = field::sqrt_m1();
        assert!(field::eq(&field::sqr(&i), &field::neg(&ONE)));
    }

    fn check_batches(half: usize, centers: usize, batches: usize) {
        for s0 in random_scalars(centers) {
            let mut walker = FastWalker::starting_at(s0, half);
            let mut next = s0;
            for _ in 0..batches {
                let keys = walker.keys_of_next_batch();
                assert_eq!(keys.len(), 2 * half + 1);
                for (scalar, key) in &keys {
                    assert_eq!(*key, key::public_of(scalar));
                }
                let expected: Vec<Scalar> = (0..=2 * half as u64)
                    .map(|i| next - Scalar::from(half as u64) + Scalar::from(i))
                    .collect();
                for e in &expected {
                    assert!(keys.iter().any(|(s, _)| s == e));
                }
                next += Scalar::from(2 * half as u64 + 1);
            }
        }
    }

    #[test]
    fn small_batches_match_dalek() {
        check_batches(1, 500, 3);
        check_batches(3, 500, 3);
        check_batches(8, 300, 3);
    }

    #[test]
    fn large_batches_match_dalek() {
        check_batches(256, 3, 3);
        check_batches(1000, 1, 2);
    }

    fn grind(target: &Target, wanted: usize) -> Vec<Hit> {
        let mut walker = FastWalker::new(64);
        let mut hits = Vec::new();
        while hits.len() < wanted {
            walker.batch(target, &mut hits);
        }
        hits
    }

    #[test]
    fn prefix_hits_verify() {
        let target = Target {
            hunts: vec![(1, Pattern::new(Kind::Account, "G?AB", "").unwrap())],
            ..Default::default()
        };
        for hit in grind(&target, 20) {
            assert!(hit.address[2..].starts_with("AB"));
            assert!(verify(&hit, &target));
        }
    }

    #[test]
    fn suffix_hits_verify() {
        let target = Target {
            hunts: vec![(1, Pattern::new(Kind::Account, "", "XY").unwrap())],
            ..Default::default()
        };
        for hit in grind(&target, 8) {
            assert!(hit.address.ends_with("XY"));
            assert!(verify(&hit, &target));
        }
        let target = Target {
            hunts: vec![(2, Pattern::new(Kind::Account, "GA", "7").unwrap())],
            ..Default::default()
        };
        for hit in grind(&target, 20) {
            assert!(hit.address.ends_with('7'));
            assert!(verify(&hit, &target));
        }
    }
}
