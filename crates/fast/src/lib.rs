//! The fast `G` kernel.
//!
//! A walker holds a center `P = s0·B` in affine coordinates and a table of
//! `T_j = j·B`. One batch looks at `P ± T_j` for `j = 1..=N` and at `P`
//! itself, all `2N + 1` of them from a single field inversion. It needs only
//! `y`. The complete addition law divides `y(P + T)` and `y(P - T)` by
//! `1 - t` and `1 + t`; multiplied by the other's denominator, and reduced
//! by the curve equation, both share one:
//!
//! ```text
//! y(P ± T_j) = ((1 + d)·y0·y_j ± w0·w_j) / (1 + d·a + d·(1 - a)·y_j²)
//! a = y0²,   w = x·(1 + d·y²)
//! ```
//!
//! Divided through by `k = d·(1 - a)`, the denominator is `κ + y_j²`, with
//! `κ = (1 + d·a) / k`: an addition. Per pair: 3 products for the batch
//! inversion, 2 for the numerators' terms and 2 for the `y`s: 3.5 per
//! candidate, where two denominators per pair cost 5.5.
//!
//! The denominator is never zero: times `1 + d·a·y_j²` it is
//! `(1 + d·a)·(1 + d·y_j²)·(1 - t²)`, and none of those vanishes, since `d`
//! is not a square and `-1` is, and the law is complete. `k` is zero only at
//! the identity: a walk that would land there reseeds. The next center
//! `P + (2N+1)·B` takes the complete law, and rides in the same inversion
//! with its own `k`, known before it from the center's fraction.
//!
//! The batch runs four lanes ([`quad`]), one pair each, each lane its own
//! chain of the batch inversion, joined for the one inversion. In the
//! browser the four products of a step are one SIMD128 product.
//!
//! `x` stays out of the batch. `P` and `-P` share `y` and differ only in the
//! sign of `x`, the payload's top bit, which moves character 51 and the
//! checksum and nothing before them. A prefix reads the same on both; a
//! suffix gets two tails from one checksum ([`layout::TOP_BIT_TAIL`]). Once
//! an address passes the full check, the sign it shows picks its key: the
//! candidate's scalar or its negation ([`key_of`]).

mod field;
pub mod gpu;
mod quad;

use curve25519_dalek::{edwards::EdwardsPoint, scalar::Scalar};
use field::{ONE, Tight, ZERO};
use quad::Quad;
use vanity::engine::FINDS_PER_CALL;
use vanity::grind::{Hit, Matcher, Secret, Walker};
use vanity::key::{self, VanityKey};
use vanity::layout::{self, Kind};

const RESEED_AFTER: u64 = 1 << 32;

/// The `N` every walker runs: batches of `2N + 1` candidates per inversion.
/// The table and the batch's scratch take about 160 KB.
pub const HALF_BATCH: usize = 1024;

/// Four table points, `T_j` to `T_j+3`, one per lane.
struct Step {
    y: Quad,
    /// `w_j = x_j·(1 + d·y_j²)`.
    w: Quad,
    /// `y_j²`: plus the center's `κ`, the denominator.
    y2: Quad,
}

/// A batch's center, with the inverse the batch before it paid for.
#[derive(Clone, Copy)]
struct Center {
    x: Tight,
    y: Tight,
    /// `1 / k`, with `k = d·(1 - y²)`.
    inv_k: Tight,
}

impl Center {
    /// `κ`, and what a table point's `y` and `w` are multiplied by.
    fn constants(&self, d: &Tight) -> [Tight; 3] {
        let kappa = field::mul_t(&one_plus_dy2(&self.y, d), &self.inv_k);
        let one_plus_d = field::carry(&field::add(&ONE, d));
        let ay = field::mul_t(&field::mul_t(&one_plus_d, &self.y), &self.inv_k);
        [kappa, ay, field::mul_t(&self.x, &kappa)]
    }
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

/// `d·(1 - y²)`.
fn k_of(y: &Tight, d: &Tight) -> Tight {
    field::mul_t(d, &field::carry(&field::sub(&ONE, &field::sqr(y))))
}

/// `1 + d·y²`.
fn one_plus_dy2(y: &Tight, d: &Tight) -> Tight {
    field::carry(&field::add(&ONE, &field::mul_t(d, &field::sqr(y))))
}

/// `start + i·step` for `i < n`, as `(X, Y, Z)`: `step` added in extended
/// coordinates (Hisil et al., `madd-2008-hwcd-3`), a complete law here.
fn walk(start: (Tight, Tight), step: (Tight, Tight), n: usize, d: &Tight) -> Vec<(Tight, Tight, Tight)> {
    let (sx, sy) = step;
    let (ymx, ypx) = (field::sub(&sy, &sx), field::add(&sy, &sx));
    let t2d = field::relax(&field::mul_t(&field::carry(&field::add(d, d)), &field::mul_t(&sx, &sy)));
    let (mut x, mut y, mut z) = (start.0, start.1, ONE);
    let mut t = field::mul_t(&x, &y);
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
    points
}

/// Inverts every value with one inversion. `false` if one is zero, and then
/// none is what it should be.
fn invert_all(values: &mut [Tight]) -> bool {
    let mut prefix = Vec::with_capacity(values.len());
    let mut acc = ONE;
    for value in values.iter() {
        prefix.push(acc);
        acc = field::mul_t(&acc, value);
    }
    let mut inv = field::invert(&acc);
    for (value, before) in values.iter_mut().zip(&prefix).rev() {
        let inverse = field::mul_t(before, &inv);
        inv = field::mul_t(&inv, value);
        *value = inverse;
    }
    !field::is_zero(&acc)
}

/// `j·B` for `j = 1..=n`, affine.
fn table(n: usize, d: &Tight) -> Vec<(Tight, Tight)> {
    let b = point_of(&Scalar::ONE);
    let points = walk(b, b, n, d);
    let mut z: Vec<Tight> = points.iter().map(|p| p.2).collect();
    assert!(invert_all(&mut z), "no multiple below n is at infinity");
    points
        .iter()
        .zip(&z)
        .map(|((x, y, _), z_inv)| (field::mul_t(x, z_inv), field::mul_t(y, z_inv)))
        .collect()
}

pub struct FastWalker {
    half: usize,
    table: Vec<Step>,
    /// `(2N+1)·B`, the stride between centers, with `d·x·y`.
    stride: (Tight, Tight, Tight),
    d: Tight,
    scalar: Scalar,
    center: Center,
    walked: u64,
    prefix: Vec<Quad>,
    passed: Vec<Passed>,
}

impl FastWalker {
    pub fn new(half_batch: usize) -> Self {
        let scalar = key::random_scalar().expect("OS randomness");
        Self::starting_at(scalar, half_batch)
    }

    /// A walker whose first center is `scalar·B`, for tests. `N` is
    /// `half_batch` rounded up to a multiple of four, for the lanes.
    pub fn starting_at(scalar: Scalar, half_batch: usize) -> Self {
        let half = half_batch.max(4).next_multiple_of(4);
        let d = curve_d();
        let table = table(half, &d)
            .chunks_exact(4)
            .map(|p| {
                let lanes = |f: &dyn Fn(&(Tight, Tight)) -> Tight| Quad::new([f(&p[0]), f(&p[1]), f(&p[2]), f(&p[3])]);
                Step {
                    y: lanes(&|(_, y)| *y),
                    w: lanes(&|(x, y)| field::mul_t(x, &one_plus_dy2(y, &d))),
                    y2: lanes(&|(_, y)| field::sqr(y)),
                }
            })
            .collect();
        let (sx, sy) = point_of(&Scalar::from(2 * half as u64 + 1));
        Self {
            half,
            table,
            stride: (sx, sy, field::mul_t(&d, &field::mul_t(&sx, &sy))),
            d,
            scalar,
            center: center_of(&scalar, &d),
            walked: 0,
            prefix: vec![Quad::new([ZERO; 4]); half / 4],
            passed: Vec::new(),
        }
    }

    fn reseed(&mut self) {
        self.scalar = key::random_scalar().expect("OS randomness");
        self.center = center_of(&self.scalar, &self.d);
        self.walked = 0;
    }

    /// Candidates per batch.
    pub fn batch_len(&self) -> usize {
        2 * self.half + 1
    }

    /// Every candidate of the next batch, as its offset from the center and
    /// its `y` bytes, advancing the walk; none if the batch was lost.
    fn candidates(&mut self) -> Vec<(i64, [u8; 32])> {
        let Some(next) = self.run_whole(&mut |_| 1) else {
            self.reseed();
            return Vec::new();
        };
        self.center = next;
        self.scalar += Scalar::from(self.batch_len() as u64);
        self.passed.drain(..).map(|(offset, y, _)| (offset, y)).collect()
    }

    /// [`FastWalker::run`] on every candidate, compiled once for all its uses.
    #[inline(never)]
    fn run_whole(&mut self, want: &mut dyn FnMut(&[u8; 32]) -> u8) -> Option<Center> {
        self.run::<false>(|_| true, want)
    }

    /// One batch. `want` sees the canonical `y` bytes of each candidate and
    /// says which signs of `x` are worth a full check; the candidates it
    /// picks land in `passed`. With `FRONT`, it only sees those whose first
    /// 32 bits pass `may`, and only they cost a whole last product. Returns
    /// the next center, or `None` if the batch is lost.
    #[inline(always)]
    fn run<const FRONT: bool>(
        &mut self,
        may: impl Fn(u32) -> bool,
        mut want: impl FnMut(&[u8; 32]) -> u8,
    ) -> Option<Center> {
        let m = self.half / 4;
        let Center { x: x0, y: y0, .. } = self.center;
        let [kappa, ay, aw] = self.center.constants(&self.d);
        let kappas = Quad::new([kappa; 4]);

        let mut acc = Quad::new([ONE; 4]);
        for (step, prefix) in self.table.iter().zip(&mut self.prefix) {
            acc = quad::mul(&quad::relax(&acc), &quad::add(&kappas, &step.y2));
            *prefix = acc;
        }
        // The next center, P + stride by the complete law: its y over dy, its
        // x over dx, and its k over dy², that is d·(dy² - ynum²) over dy².
        let (qx, qy, qdxy) = self.stride;
        let (x0l, y0l) = (field::relax(&x0), field::relax(&y0));
        let (qx, qy) = (field::relax(&qx), field::relax(&qy));
        let xnum = field::add(&field::mul(&x0l, &qy), &field::mul(&y0l, &qx));
        let ynum = field::carry(&field::add(&field::mul(&y0l, &qy), &field::mul(&x0l, &qx)));
        let t = field::mul_t(&field::mul_t(&x0, &y0), &qdxy);
        let (dy, dx) = (field::carry(&field::sub(&ONE, &t)), field::carry(&field::add(&ONE, &t)));
        let dy2 = field::sqr(&dy);
        let k = field::mul_t(&self.d, &field::carry(&field::sub(&dy2, &field::sqr(&ynum))));
        let last = quad::relax(&Quad::new([dy, dx, k, ONE]));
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
        let [inv_dy, inv_dx, inv_num, _] = quad::mul(&quad::relax(&self.prefix[m - 1]), &quad::relax(&inv)).lanes();
        inv = quad::mul(&quad::relax(&inv), &last);
        let next = Center {
            x: field::mul(&xnum, &field::relax(&inv_dx)),
            y: field::mul_t(&ynum, &inv_dy),
            inv_k: field::mul_t(&dy2, &inv_num),
        };
        // A wrong product would break the next center, and every batch after
        // it would look at keys no scalar of the walk has.
        if !sound(&next, &self.d) {
            return None;
        }

        let yb = field::to_bytes(&y0);
        let w = want(&yb);
        if w != 0 {
            self.passed.push((0, yb, w));
        }
        let (ay, aw) = (quad::relax(&Quad::new([ay; 4])), quad::relax(&Quad::new([aw; 4])));
        for q in (0..m).rev() {
            let step = &self.table[q];
            let inv_den = if q > 0 {
                let inv_den = quad::mul(&quad::relax(&self.prefix[q - 1]), &quad::relax(&inv));
                inv = quad::mul(&quad::relax(&inv), &quad::add(&kappas, &step.y2));
                inv_den
            } else {
                inv
            };
            let inv_den = quad::relax(&inv_den);
            let alpha = quad::mul(&ay, &quad::relax(&step.y));
            let beta = quad::mul(&aw, &quad::relax(&step.w));
            let (plus, minus) = (quad::add(&alpha, &beta), quad::sub(&alpha, &beta));
            let mut seen = [[true; 4]; 2];
            if FRONT {
                seen = [&plus, &minus].map(|num| quad::low32(num, &inv_den).map(|low| may(first(low))));
                if seen == [[false; 4]; 2] {
                    continue;
                }
            }
            let ys = [&plus, &minus].map(|num| quad::mul(num, &inv_den).lanes());
            for lane in 0..4 {
                let j = (4 * q + lane + 1) as i64;
                for (side, offset) in [j, -j].into_iter().enumerate() {
                    if !seen[side][lane] {
                        continue;
                    }
                    let yb = field::to_bytes(&ys[side][lane]);
                    let w = want(&yb);
                    if w != 0 {
                        self.passed.push((offset, yb, w));
                    }
                }
            }
        }
        Some(next)
    }
}

/// `scalar·B` as a center. The identity has no `1 / k`: its batch finds
/// nothing, and the walk moves on.
fn center_of(scalar: &Scalar, d: &Tight) -> Center {
    let (x, y) = point_of(scalar);
    Center {
        x,
        y,
        inv_k: field::invert(&k_of(&y, d)),
    }
}

/// On the curve, with its own `1 / k`.
fn sound(c: &Center, d: &Tight) -> bool {
    on_curve(&c.x, &c.y, d) && field::eq(&field::mul_t(&c.inv_k, &k_of(&c.y, d)), &ONE)
}

/// The key of `payload`, a candidate's `y` under either sign of `x`: the
/// candidate's own scalar, or its negation, whose point is `(-x, y)`. `None`
/// if it is neither: then `payload` is not that candidate's.
fn key_of(scalar: Scalar, payload: &[u8; 32]) -> Option<VanityKey> {
    [scalar, -scalar]
        .into_iter()
        .map(|scalar| VanityKey::new(scalar).expect("OS randomness"))
        .find(|key| key.public() == *payload)
}

/// Checks a candidate, `scalar`'s `y`, under each sign of `x` worth it, and
/// adds its finds to `hits`. `false` if a find's key is not its scalar's.
fn report(scalar: Scalar, y: &[u8; 32], signs: u8, matcher: &dyn Matcher, hits: &mut Vec<Hit>) -> bool {
    for odd in [false, true] {
        if signs >> odd as u8 & 1 == 0 {
            continue;
        }
        let mut payload = *y;
        payload[31] |= (odd as u8) << 7;
        let address = layout::encode(Kind::Account, &payload);
        if let Some(found) = matcher.check(&address) {
            let Some(key) = key_of(scalar, &payload) else {
                return false;
            };
            hits.push(Hit {
                kind: Kind::Account,
                payload,
                address: String::from_utf8(address.to_vec()).expect("ASCII"),
                secret: Box::new(Secret::Scalar(key)),
                found,
            });
        }
    }
    true
}

/// `-x² + y² = 1 + d·x²·y²`.
fn on_curve(x: &Tight, y: &Tight, d: &Tight) -> bool {
    let (x2, y2) = (field::sqr(x), field::sqr(y));
    let lhs = field::carry(&field::sub(&y2, &x2));
    let rhs = field::carry(&field::add(&ONE, &field::mul_t(d, &field::mul_t(&x2, &y2))));
    field::eq(&lhs, &rhs)
}

/// The first 32 bits of a payload, as a filter reads them, from the low 32 of
/// its `y`, which a payload holds little-endian.
#[inline(always)]
fn first(low: u32) -> u32 {
    low.swap_bytes()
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
        // A suffix needs the whole y, for its checksum.
        let next = if tails {
            self.run_whole(&mut |y| wanted(matcher, true, y))
        } else {
            self.run::<true>(|first| matcher.may(first, None), |y| wanted(matcher, false, y))
        };
        let Some(next) = next else {
            self.reseed();
            return 0;
        };
        let mut passed = std::mem::take(&mut self.passed);
        // A hunt of a letter or two passes a large share of a batch, and each
        // find pays for its key: stop at what the engine keeps of a call.
        for (offset, y, signs) in &passed {
            if hits.len() - before >= FINDS_PER_CALL {
                break;
            }
            report(offset_scalar(&s0, *offset), y, *signs, matcher, hits);
        }
        passed.clear();
        self.passed = passed;
        self.center = next;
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

    impl FastWalker {
        /// [`FastWalker::candidates`], with the scalar of each.
        fn ys_of_next_batch(&mut self) -> Vec<(Scalar, [u8; 32])> {
            let s0 = self.scalar;
            let candidates = self.candidates();
            candidates
                .into_iter()
                .map(|(offset, y)| (offset_scalar(&s0, offset), y))
                .collect()
        }
    }

    /// The `y` bytes of `scalar·B`, through dalek.
    fn y_of(scalar: &Scalar) -> [u8; 32] {
        let mut y = key::public_of(scalar);
        y[31] &= 0x7f;
        y
    }

    fn check_batches(half: usize, centers: usize, batches: usize) {
        for s0 in random_scalars(centers) {
            let mut walker = FastWalker::starting_at(s0, half);
            let mut next = s0;
            for _ in 0..batches {
                let keys = walker.ys_of_next_batch();
                assert_eq!(keys.len(), 2 * half + 1);
                for (scalar, y) in &keys {
                    assert_eq!(*y, y_of(scalar));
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
        check_batches(4, 500, 3);
        check_batches(8, 300, 3);
        check_batches(12, 200, 3);
    }

    #[test]
    fn the_law_has_no_exception_but_the_identity() {
        // P = ±T_3: one candidate is the identity, another a doubling.
        for start in [Scalar::from(3u64), -Scalar::from(3u64)] {
            let mut walker = FastWalker::starting_at(start, 8);
            for _ in 0..2 {
                let keys = walker.ys_of_next_batch();
                assert_eq!(keys.len(), 17);
                assert!(keys.iter().all(|(scalar, y)| *y == y_of(scalar)));
            }
        }
        // A walk whose next center is the identity reseeds.
        let mut walker = FastWalker::starting_at(-Scalar::from(17u64), 8);
        assert!(walker.ys_of_next_batch().is_empty());
        let keys = walker.ys_of_next_batch();
        assert_eq!(keys.len(), 17);
        assert!(keys.iter().all(|(scalar, y)| *y == y_of(scalar)));
    }

    /// The candidates the front filter lets through are exactly those whose
    /// `y` it would have passed. From fixed scalars, so that the one key in
    /// 2^18 the 32-bit limbs miss cannot fail it now and then.
    #[test]
    fn the_front_sees_every_key() {
        let may = |first: u32| first < 1 << 29;
        for start in [1u64 << 40, 0x9e37_79b9_7f4a_7c15] {
            let [mut whole, mut front] = [0; 2].map(|_| FastWalker::starting_at(Scalar::from(start), 256));
            for _ in 0..40 {
                let mut expected = Vec::new();
                for (scalar, y) in whole.ys_of_next_batch() {
                    if may(u32::from_be_bytes(y[..4].try_into().unwrap())) {
                        expected.push((scalar, y));
                    }
                }
                let s0 = front.scalar;
                front.center = front.run::<true>(may, |_| 1).expect("no identity here");
                front.scalar += Scalar::from(front.batch_len() as u64);
                let mut seen: Vec<_> = front.passed.drain(..).collect();
                // The center is tried whole, whatever its first bits.
                seen.retain(|(_, y, _)| may(u32::from_be_bytes(y[..4].try_into().unwrap())));
                let seen: Vec<_> = seen.iter().map(|(at, y, _)| (offset_scalar(&s0, *at), *y)).collect();
                assert_eq!(seen, expected);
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
