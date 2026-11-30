//! The fast `G` kernel.
//!
//! A walker holds a center `P = s0·B` in affine coordinates and a table of
//! `T_j = j·B`. One batch looks at `P ± T_j` for `j = 1..=N` and at `P`
//! itself, all `2N + 1` of them from a single field inversion. It needs only
//! `y`, which the dual addition law gives with no product in the numerator:
//!
//! ```text
//! y(P ± T_j) = (c ∓ e_j) / (x0·y_j ∓ y0·x_j),   c = x0·y0, e_j = x_j·y_j
//! ```
//!
//! Both denominators come from the same two products. Per pair: 2 products,
//! 6 for the batch inversion, 2 for the `y`s: 5 per candidate, where the
//! usual law, whose numerators are products too, costs 5.5.
//!
//! The batch runs four lanes ([`quad`]): `P ± T_j` and `P ± T_j+1`, each
//! lane its own chain of the batch inversion, joined for the one inversion.
//! In the browser the four products of a step are one SIMD128 product.
//!
//! The dual law is not complete: a denominator is zero when `P = ±T_j`, that
//! is when the walk's scalar is `±j`. A random walk never meets one (2N
//! chances in 2^252); if it does, the batch's product is zero and the walker
//! reseeds. The next center `P + (2N+1)·B` takes the complete law and rides
//! in the same inversion.
//!
//! `x` stays out of the batch. `P` and `-P` share `y` and differ only in the
//! sign of `x`, the payload's top bit, which moves character 51 and the
//! checksum and nothing before them. A prefix reads the same on both; a
//! suffix gets two tails from one checksum ([`layout::TOP_BIT_TAIL`]). Once
//! an address passes the full check, the sign it shows picks its key: the
//! candidate's scalar if `x` has that sign, its negation if not. That costs
//! one inversion per find.

mod field;
mod quad;

use curve25519_dalek::{edwards::EdwardsPoint, scalar::Scalar};
use field::{ONE, Tight, ZERO};
use quad::{Quad, QuadLoose};
use vanity::engine::FINDS_PER_CALL;
use vanity::grind::{Hit, Matcher, Secret, Walker};
use vanity::key::{self, VanityKey};
use vanity::layout::{self, Kind};

const RESEED_AFTER: u64 = 1 << 32;

/// The `N` every walker runs: batches of `2N + 1` candidates per inversion.
/// The table and the batch's scratch take about 370 KB.
pub const HALF_BATCH: usize = 1024;

/// An affine point with `x·y` precomputed.
#[derive(Clone, Copy)]
struct Entry {
    x: Tight,
    y: Tight,
    xy: Tight,
}

/// Table points `T_j` and `T_j+1`, as the batch's lanes read them.
struct Pair {
    /// `[y_j, x_j, y_j+1, x_j+1]`: times `[x0, y0, x0, y0]`, the products
    /// both denominators of each point come from.
    yx: Quad,
    /// `[-e_j, e_j, -e_j+1, e_j+1]`: plus `c`, the four numerators.
    ne: Quad,
}

/// A candidate that passed the filter: its offset from the center, its `y`
/// bytes, and which signs of `x` (bit 0 even, bit 1 odd) are worth a check.
type Passed = (i64, [u8; 32], u8);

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

fn entry_of(scalar: &Scalar) -> Entry {
    let (x, y) = point_of(scalar);
    Entry {
        x,
        y,
        xy: field::mul_t(&x, &y),
    }
}

/// `j·B` for `j = 1..=n`: `B` added in extended coordinates (Hisil et al.,
/// `madd-2008-hwcd-3`), then every `Z` inverted in one batch.
fn table(n: usize, d: &Tight) -> Vec<Entry> {
    let (bx, by) = point_of(&Scalar::ONE);
    let (ymx, ypx) = (field::sub(&by, &bx), field::add(&by, &bx));
    let t2d = field::relax(&field::mul_t(&field::carry(&field::add(d, d)), &field::mul_t(&bx, &by)));
    let (mut x, mut y, mut z) = (bx, by, ONE);
    let mut t = field::mul_t(&bx, &by);
    let mut points = Vec::with_capacity(n);
    points.push((x, y, z));
    for _ in 1..n {
        let a = field::mul(&field::sub(&y, &x), &ymx);
        let b = field::mul(&field::add(&y, &x), &ypx);
        let c = field::mul(&field::relax(&t), &t2d);
        let dz = field::carry(&field::add(&z, &z));
        let (e, h) = (field::sub(&b, &a), field::add(&b, &a));
        let (f, g) = (field::sub(&dz, &c), field::add(&dz, &c));
        (x, y, t, z) = (
            field::mul(&e, &f),
            field::mul(&g, &h),
            field::mul(&e, &h),
            field::mul(&f, &g),
        );
        points.push((x, y, z));
    }
    let mut prefix = Vec::with_capacity(n);
    let mut acc = ONE;
    for (_, _, z) in &points {
        acc = field::mul_t(&acc, z);
        prefix.push(acc);
    }
    let mut inv = field::invert(&acc);
    let mut out = vec![
        Entry {
            x: ZERO,
            y: ZERO,
            xy: ZERO
        };
        n
    ];
    for i in (0..n).rev() {
        let (x, y, z) = points[i];
        let zinv = if i > 0 {
            let zinv = field::mul_t(&prefix[i - 1], &inv);
            inv = field::mul_t(&inv, &z);
            zinv
        } else {
            inv
        };
        let (x, y) = (field::mul_t(&x, &zinv), field::mul_t(&y, &zinv));
        out[i] = Entry {
            x,
            y,
            xy: field::mul_t(&x, &y),
        };
    }
    out
}

pub struct FastWalker {
    half: usize,
    table: Vec<Pair>,
    /// `e_j = x_j·y_j`, for the sign of `x` of a find.
    xy: Vec<Tight>,
    /// `(2N+1)·B`, the stride between centers, with `d·x·y`.
    stride: (Tight, Tight, Tight),
    d: Tight,
    scalar: Scalar,
    x0: Tight,
    y0: Tight,
    walked: u64,
    /// The batch's `y` denominators by lane, `P ± T_j` and `P ± T_j+1` per
    /// pair, then the next center's two.
    dens: Vec<QuadLoose>,
    prefix: Vec<Quad>,
    passed: Vec<Passed>,
}

impl FastWalker {
    pub fn new(half_batch: usize) -> Self {
        let scalar = key::random_scalar().expect("OS randomness");
        Self::starting_at(scalar, half_batch)
    }

    /// A walker whose first center is `scalar·B`, for tests. `N` is
    /// `half_batch` rounded up to an even number, for the lanes.
    pub fn starting_at(scalar: Scalar, half_batch: usize) -> Self {
        let half = half_batch.max(2).next_multiple_of(2);
        let d = curve_d();
        let entries = table(half, &d);
        let pairs = entries
            .chunks_exact(2)
            .map(|p| Pair {
                yx: Quad::new([p[0].y, p[0].x, p[1].y, p[1].x]),
                ne: Quad::new([field::neg(&p[0].xy), p[0].xy, field::neg(&p[1].xy), p[1].xy]),
            })
            .collect();
        let s = entry_of(&Scalar::from(2 * half as u64 + 1));
        let (x0, y0) = point_of(&scalar);
        Self {
            half,
            table: pairs,
            xy: entries.iter().map(|e| e.xy).collect(),
            stride: (s.x, s.y, field::mul_t(&d, &s.xy)),
            d,
            scalar,
            x0,
            y0,
            walked: 0,
            dens: vec![quad::ZERO; half / 2 + 1],
            prefix: vec![Quad::new([ZERO; 4]); half / 2],
            passed: Vec::new(),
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
    /// advancing the walk. For tests: it pays an inversion per candidate.
    pub fn keys_of_next_batch(&mut self) -> Vec<(Scalar, [u8; 32])> {
        let s0 = self.scalar;
        let Some(next) = self.run(|_| 1) else {
            self.reseed();
            return Vec::new();
        };
        let keys = std::mem::take(&mut self.passed)
            .into_iter()
            .map(|(offset, y, _)| {
                let mut key = y;
                key[31] |= (self.x_is_odd(offset) as u8) << 7;
                (offset_scalar(&s0, offset), key)
            })
            .collect();
        (self.x0, self.y0) = next;
        self.scalar += Scalar::from(self.batch_len() as u64);
        keys
    }

    /// One batch. `want` sees the canonical `y` bytes of each candidate and
    /// says which signs of `x` are worth a full check; the candidates it
    /// picks land in `passed`. Returns the next center, or `None` if a
    /// denominator was zero and the batch is lost.
    #[inline(always)]
    fn run(&mut self, mut want: impl FnMut(&[u8; 32]) -> u8) -> Option<(Tight, Tight)> {
        let m = self.half / 2;
        let (x0, y0) = (self.x0, self.y0);
        let c = field::mul_t(&x0, &y0);
        let center = quad::relax(&Quad::new([x0, y0, x0, y0]));

        let mut acc = Quad::new([ONE; 4]);
        for (q, pair) in self.table.iter().enumerate() {
            let den = quad::cross(&quad::mul(&center, &quad::relax(&pair.yx)));
            self.dens[q] = den;
            acc = quad::mul(&quad::relax(&acc), &den);
            self.prefix[q] = acc;
        }
        // The next center: P + stride by the complete law, denominators
        // 1 - t (for y) and 1 + t (for x), in lanes 0 and 1.
        let (qx, qy, qdxy) = self.stride;
        let (x0l, y0l) = (field::relax(&x0), field::relax(&y0));
        let (qx, qy) = (field::relax(&qx), field::relax(&qy));
        let xnum = field::add(&field::mul(&x0l, &qy), &field::mul(&y0l, &qx));
        let ynum = field::add(&field::mul(&y0l, &qy), &field::mul(&x0l, &qx));
        let t = field::mul_t(&c, &qdxy);
        let (dy, dx) = (field::carry(&field::sub(&ONE, &t)), field::carry(&field::add(&ONE, &t)));
        let last = quad::relax(&Quad::new([dy, dx, ONE, ONE]));
        self.dens[m] = last;
        acc = quad::mul(&quad::relax(&acc), &last);

        // One inversion for the four lanes' products.
        let [a, b, e, f] = acc.lanes();
        let (ab, ef) = (field::mul_t(&a, &b), field::mul_t(&e, &f));
        let all = field::mul_t(&ab, &ef);
        if field::is_zero(&all) {
            return None;
        }
        let inv_all = field::invert(&all);
        let (inv_ab, inv_ef) = (field::mul_t(&ef, &inv_all), field::mul_t(&ab, &inv_all));
        let mut inv = Quad::new([
            field::mul_t(&b, &inv_ab),
            field::mul_t(&a, &inv_ab),
            field::mul_t(&f, &inv_ef),
            field::mul_t(&e, &inv_ef),
        ]);
        let [inv_dy, inv_dx, _, _] = quad::mul(&quad::relax(&self.prefix[m - 1]), &quad::relax(&inv)).lanes();
        inv = quad::mul(&quad::relax(&inv), &last);
        let next = (
            field::mul(&xnum, &field::relax(&inv_dx)),
            field::mul(&ynum, &field::relax(&inv_dy)),
        );
        // A wrong product would put the next center off the curve, and every
        // batch after it would look at keys no scalar of the walk has.
        if !on_curve(&next, &self.d) {
            return None;
        }

        let yb = field::to_bytes(&y0);
        let w = want(&yb);
        if w != 0 {
            self.passed.push((0, yb, w));
        }
        let cs = Quad::new([c; 4]);
        for q in (0..m).rev() {
            let inv_den = if q > 0 {
                let inv_den = quad::mul(&quad::relax(&self.prefix[q - 1]), &quad::relax(&inv));
                inv = quad::mul(&quad::relax(&inv), &self.dens[q]);
                inv_den
            } else {
                inv
            };
            let ys = quad::mul(&quad::add(&cs, &self.table[q].ne), &quad::relax(&inv_den)).lanes();
            let j = 2 * q as i64 + 1;
            for (y, offset) in ys.iter().zip([j, -j, j + 1, -j - 1]) {
                let yb = field::to_bytes(y);
                let w = want(&yb);
                if w != 0 {
                    self.passed.push((offset, yb, w));
                }
            }
        }
        Some(next)
    }

    /// Whether `x` is odd at `offset` from the current center, by the
    /// complete law: `x(P ± T_j) = (x0·y_j ± y0·x_j) / (1 ± c·d·x_j·y_j)`,
    /// whose numerator is the other sign's `y` denominator.
    fn x_is_odd(&self, offset: i64) -> bool {
        if offset == 0 {
            return field::is_odd(&self.x0);
        }
        let j = offset.unsigned_abs() as usize - 1;
        let dens = self.dens[j / 2].lanes();
        let lane = 2 * (j % 2);
        let c = field::mul_t(&self.x0, &self.y0);
        let t = field::mul_t(&c, &field::mul_t(&self.d, &self.xy[j]));
        let (num, den) = if offset > 0 {
            (dens[lane + 1], field::add(&ONE, &t))
        } else {
            (dens[lane], field::sub(&ONE, &t))
        };
        field::is_odd(&field::mul(&num, &field::relax(&field::invert(&field::carry(&den)))))
    }
}

/// `-x² + y² = 1 + d·x²·y²`.
fn on_curve((x, y): &(Tight, Tight), d: &Tight) -> bool {
    let (x2, y2) = (field::sqr(x), field::sqr(y));
    let lhs = field::carry(&field::sub(&y2, &x2));
    let rhs = field::carry(&field::add(&ONE, &field::mul_t(d, &field::mul_t(&x2, &y2))));
    field::eq(&lhs, &rhs)
}

/// Which signs of `x` a candidate is worth checking under: bit 0 even, bit 1
/// odd. Without suffixes the sign changes nothing the matcher reads, so the
/// even one stands for both.
#[inline(always)]
fn wanted(matcher: &dyn Matcher, tails: bool, y: &[u8; 32]) -> u8 {
    let head = layout::head(Kind::Account, y);
    if !tails {
        return matcher.want(head, None) as u8;
    }
    let tail = layout::tail(Kind::Account, y);
    matcher.want(head, Some(tail)) as u8 | (matcher.want(head, Some(tail ^ layout::TOP_BIT_TAIL)) as u8) << 1
}

#[cfg(test)]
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
        let tails = matcher.tails();
        let Some(next) = self.run(|y| wanted(matcher, tails, y)) else {
            self.reseed();
            return 0;
        };
        let mut passed = std::mem::take(&mut self.passed);
        // A hunt of a letter or two passes a large share of a batch, and each
        // find pays for its key: stop at what the engine keeps of a call.
        'passed: for &(offset, y, signs) in &passed {
            for odd in [false, true] {
                if hits.len() - before == FINDS_PER_CALL {
                    break 'passed;
                }
                if signs >> odd as u8 & 1 == 0 {
                    continue;
                }
                let mut payload = y;
                payload[31] |= (odd as u8) << 7;
                let address = layout::encode(Kind::Account, &payload);
                if let Some(found) = matcher.check(&address) {
                    // The address is the candidate's if x has its sign, else its negation's.
                    let s = offset_scalar(&s0, offset);
                    let scalar = if self.x_is_odd(offset) == odd { s } else { -s };
                    let key = VanityKey::new(scalar).expect("OS randomness");
                    hits.push(Hit {
                        kind: Kind::Account,
                        payload,
                        address: String::from_utf8(address.to_vec()).expect("ASCII"),
                        secret: Secret::Scalar(key),
                        found,
                    });
                }
            }
        }
        passed.clear();
        self.passed = passed;
        (self.x0, self.y0) = next;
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
        check_batches(2, 500, 3);
        check_batches(4, 500, 3);
        check_batches(8, 300, 3);
    }

    #[test]
    fn a_walk_onto_the_table_reseeds() {
        // P = T_3 zeroes the dual denominator of P + T_3, and P = -T_3 that of P - T_3.
        for start in [Scalar::from(3u64), -Scalar::from(3u64)] {
            let mut walker = FastWalker::starting_at(start, 8);
            assert!(walker.keys_of_next_batch().is_empty());
            let keys = walker.keys_of_next_batch();
            assert_eq!(keys.len(), 17);
            for (scalar, key) in &keys {
                assert_eq!(*key, key::public_of(scalar));
            }
        }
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
