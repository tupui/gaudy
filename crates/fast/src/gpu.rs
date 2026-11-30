//! The module's side of the GPU's `G` kernel (`web/src/grind/shader.js`).
//!
//! The GPU runs the batch of [`FastWalker`], one center per invocation, for
//! many centers at once. It only ever holds public data: the constants of
//! centers `(s + i·(2N+1))·B`, the table of `j·B`, and the filters. It
//! answers with records, a position and the `y` it found there. The scalars
//! stay here, and only here does a position become a key. A key is made from
//! its own scalar and must have that `y`, so a wrong or a forged record can
//! lose a find, never sell a wrong one; the page then stops using the GPU.
//!
//! A position counts the keys around each center in turn: `P + T_1`,
//! `P - T_1`, `P + T_2`, up to `P - T_N`. The center itself is left out.
//!
//! Before it grinds, a GPU has to pass a [`Probe`]: exactly the candidates
//! of a job that this module's own kernel finds.

use std::collections::{BTreeSet, VecDeque};

use curve25519_dalek::scalar::Scalar;
use vanity::engine::FINDS_PER_CALL;
use vanity::grind::{Hit, Matcher, Target};
use vanity::key;
use vanity::layout;

use crate::field::{self, Tight};
use crate::{Center, FastWalker, curve_d, invert_all, on_curve, one_plus_dy2, point_of, report, table, walk, wanted};

/// The `N` of the shader: pairs per center.
pub const HALF: usize = 256;
/// Keys per center.
const KEYS: usize = 2 * HALF;
/// A record: a position, and the eight words of its `y`.
pub const RECORD: usize = 9;
/// Jobs handed out and not answered yet; the oldest is given up beyond it.
const IN_FLIGHT: usize = 4;

/// The GPU's answer is not what its job's scalars give: it cannot be used.
#[derive(Debug, PartialEq, Eq)]
pub struct Wrong;

struct Job {
    id: u32,
    /// The scalar of its first center.
    scalar: Scalar,
    centers: usize,
}

pub struct GpuWalker {
    d: Tight,
    /// `(2N+1)·B`, between centers.
    stride: (Tight, Tight),
    /// The next job's first center.
    scalar: Scalar,
    point: (Tight, Tight),
    jobs: VecDeque<Job>,
    next: u32,
}

impl Default for GpuWalker {
    fn default() -> Self {
        Self::starting_at(key::random_scalar().expect("OS randomness"))
    }
}

impl GpuWalker {
    /// A walker whose first center is `scalar·B`, for tests.
    fn starting_at(scalar: Scalar) -> Self {
        Self {
            d: curve_d(),
            stride: point_of(&Scalar::from(KEYS as u64 + 1)),
            scalar,
            point: point_of(&scalar),
            jobs: VecDeque::new(),
            next: 0,
        }
    }

    fn reseed(&mut self) {
        self.scalar = key::random_scalar().expect("OS randomness");
        self.point = point_of(&self.scalar);
    }

    /// A job of `centers` centers: its id, and each center's constants, in
    /// the shader's limbs.
    pub fn job(&mut self, centers: usize) -> (u32, Vec<u32>) {
        loop {
            let scalar = self.scalar;
            if let Some(constants) = self.advance(centers) {
                self.next = self.next.wrapping_add(1);
                self.jobs.push_back(Job {
                    id: self.next,
                    scalar,
                    centers,
                });
                if self.jobs.len() > IN_FLIGHT {
                    self.jobs.pop_front();
                }
                return (self.next, constants);
            }
            // A center at the identity, or a wrong product.
            self.reseed();
        }
    }

    /// The constants of the next `centers` centers, moving past them. All
    /// their inverses, and the next center's, come from one inversion.
    fn advance(&mut self, centers: usize) -> Option<Vec<u32>> {
        let points = walk(self.point, self.stride, centers + 1, &self.d);
        // Z, and k·Z² = d·(Z² - Y²), of each.
        let squares: Vec<Tight> = points.iter().map(|(_, _, z)| field::sqr(z)).collect();
        let mut inverses: Vec<Tight> = points
            .iter()
            .zip(&squares)
            .flat_map(|((_, y, z), z2)| {
                let k = field::carry(&field::sub(z2, &field::sqr(y)));
                [*z, field::mul_t(&self.d, &k)]
            })
            .collect();
        if !invert_all(&mut inverses) {
            return None;
        }
        let mut centers_out = Vec::with_capacity(centers);
        for (((x, y, _), z2), inverse) in points.iter().zip(&squares).zip(inverses.chunks_exact(2)) {
            centers_out.push(Center {
                x: field::mul_t(x, &inverse[0]),
                y: field::mul_t(y, &inverse[0]),
                inv_k: field::mul_t(z2, &inverse[1]),
            });
        }
        let next = centers_out.pop()?;
        if !on_curve(&next.x, &next.y, &self.d) {
            return None;
        }
        self.point = (next.x, next.y);
        self.scalar += Scalar::from(centers as u64 * (KEYS as u64 + 1));
        Some(
            centers_out
                .iter()
                .flat_map(|center| center.constants(&self.d))
                .flat_map(|x| limbs(&x))
                .collect(),
        )
    }

    /// The finds of a job among its `records`, added to `hits`: at most
    /// what an engine keeps of a call. Returns the keys the job tried. An
    /// unknown job gives nothing: it was given up, or answered already.
    pub fn done(&mut self, id: u32, records: &[u32], matcher: &dyn Matcher, hits: &mut Vec<Hit>) -> Result<u64, Wrong> {
        let Some(at) = self.jobs.iter().position(|job| job.id == id) else {
            return Ok(0);
        };
        let job = self.jobs.remove(at).expect("just found");
        let before = hits.len();
        let tails = matcher.tails();
        for (position, y) in parse(records, job.centers)? {
            if hits.len() - before >= FINDS_PER_CALL {
                break;
            }
            let signs = wanted(matcher, tails, &y);
            if !report(scalar_at(&job.scalar, position), &y, signs, matcher, hits) {
                return Err(Wrong);
            }
        }
        // As a batch's: no two finds of different jobs have related keys,
        // but those of the jobs already out.
        if hits.len() > before {
            self.reseed();
        }
        Ok((job.centers * KEYS) as u64)
    }
}

/// The scalar of a position, `scalar` being its job's first center's.
fn scalar_at(scalar: &Scalar, position: usize) -> Scalar {
    let center = scalar + Scalar::from((position / KEYS * (KEYS + 1)) as u64);
    let around = position % KEYS;
    let j = Scalar::from((around / 2 + 1) as u64);
    if around.is_multiple_of(2) {
        center + j
    } else {
        center - j
    }
}

/// Records as positions and `y` bytes, if each can be one of the job's.
fn parse(records: &[u32], centers: usize) -> Result<Vec<(usize, [u8; 32])>, Wrong> {
    if !records.len().is_multiple_of(RECORD) {
        return Err(Wrong);
    }
    records
        .chunks_exact(RECORD)
        .map(|record| {
            let mut y = [0u8; 32];
            for (bytes, word) in y.chunks_exact_mut(4).zip(&record[1..]) {
                bytes.copy_from_slice(&word.to_le_bytes());
            }
            let position = record[0] as usize;
            (position < centers * KEYS && y[31] < 0x80)
                .then_some((position, y))
                .ok_or(Wrong)
        })
        .collect()
}

/// A job like any other, but whose keys are only used to test a GPU.
pub struct Probe {
    scalar: Scalar,
    centers: usize,
}

impl Probe {
    /// A probe of `centers` centers, and their constants.
    pub fn new(centers: usize) -> (Self, Vec<u32>) {
        let mut walker = GpuWalker::default();
        let (_, constants) = walker.job(centers);
        let scalar = walker.jobs[0].scalar;
        (Self { scalar, centers }, constants)
    }

    /// Whether `records` are exactly what the probe holds for `target`.
    pub fn passes(&self, records: &[u32], target: &Target) -> bool {
        probe(self.scalar, self.centers, records, target)
    }
}

/// Whether a GPU's `records` for the first job of a walker started at
/// `scalar`, of `centers` centers, hold exactly the candidates `target`
/// wants. This module's own kernel runs the same centers to tell.
fn probe(scalar: Scalar, centers: usize, records: &[u32], target: &Target) -> bool {
    let wants = |y: &[u8; 32]| wanted(target, target.tails(), y) != 0;
    let mut walker = FastWalker::starting_at(scalar, HALF);
    let mut expected = BTreeSet::new();
    for center in 0..centers {
        for (offset, y) in walker.candidates() {
            if offset != 0 && wants(&y) {
                let around = 2 * (offset.unsigned_abs() as usize - 1) + (offset < 0) as usize;
                expected.insert((center * KEYS + around, y));
            }
        }
    }
    parse(records, centers).is_ok_and(|found| {
        let found: BTreeSet<_> = found.into_iter().filter(|(_, y)| wants(y)).collect();
        !expected.is_empty() && found == expected
    })
}

/// The shader's table: `y`, `w` and `y²` of `j·B` for `j = 1..=N`.
pub fn table_limbs() -> Vec<u32> {
    let d = curve_d();
    table(HALF, &d)
        .iter()
        .flat_map(|(x, y)| [*y, field::mul_t(x, &one_plus_dy2(y, &d)), field::sqr(y)])
        .flat_map(|x| limbs(&x))
        .collect()
}

/// The shader's filters: the words' bitmaps, zero without an index, then
/// the checksum's table and what the sign of `x` does to a tail.
pub fn filters(target: &Target) -> Vec<u32> {
    let mut out: Vec<u32> = target.words.iter().flat_map(|w| w.head_bitmaps()).collect();
    out.resize(3 << 15, 0);
    out.extend(layout::account_checksums());
    out.push(layout::TOP_BIT_TAIL);
    out
}

/// A field element as the shader holds it: 20 limbs of 13 bits.
fn limbs(x: &Tight) -> [u32; 20] {
    let bytes = field::to_bytes(x);
    core::array::from_fn(|i| {
        let at = 13 * i;
        let word = (0..3).fold(0u32, |word, k| {
            word | u32::from(*bytes.get(at / 8 + k).unwrap_or(&0)) << (8 * k)
        });
        word >> (at % 8) & 0x1fff
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::center_of;
    use vanity::grind::verify;
    use vanity::layout::{Kind, Pattern};

    fn hunting(prefix: &str, suffix: &str) -> Target {
        Target {
            hunts: vec![(1, Pattern::new(Kind::Account, prefix, suffix).unwrap())],
            ..Default::default()
        }
    }

    /// What a right GPU answers for a job: every key `target` wants.
    fn answer(scalar: Scalar, centers: usize, target: &Target) -> Vec<u32> {
        let mut records = Vec::new();
        for position in 0..centers * KEYS {
            let mut y = key::public_of(&scalar_at(&scalar, position));
            y[31] &= 0x7f;
            if wanted(target, target.tails(), &y) != 0 {
                records.push(position as u32);
                records.extend(y.chunks_exact(4).map(|w| u32::from_le_bytes(w.try_into().unwrap())));
            }
        }
        records
    }

    #[test]
    fn a_job_holds_the_centers_of_the_walk() {
        let scalar = key::random_scalar().unwrap();
        let mut walker = GpuWalker::starting_at(scalar);
        let d = curve_d();
        let mut center = scalar;
        for centers in [1, 5, 3] {
            let (_, constants) = walker.job(centers);
            assert_eq!(constants.len(), centers * 60);
            for got in constants.chunks_exact(60) {
                let want = center_of(&center, &d).constants(&d);
                assert_eq!(got, want.iter().flat_map(limbs).collect::<Vec<_>>());
                center += Scalar::from(KEYS as u64 + 1);
            }
        }
        assert_eq!(walker.scalar, center);
    }

    #[test]
    fn records_become_finds_that_verify() {
        for (prefix, suffix) in [("G?A", ""), ("", "Q"), ("GA", "7")] {
            let target = hunting(prefix, suffix);
            let scalar = key::random_scalar().unwrap();
            let mut walker = GpuWalker::starting_at(scalar);
            let (id, _) = walker.job(2);
            let mut hits = Vec::new();
            let tried = walker.done(id, &answer(scalar, 2, &target), &target, &mut hits);
            assert_eq!(tried, Ok(2 * KEYS as u64));
            assert!(!hits.is_empty() && hits.iter().all(|hit| verify(hit, &target)));
            // Its finds were the last of that chain, and it is answered once.
            assert_ne!(walker.scalar, scalar + Scalar::from(2 * (KEYS as u64 + 1)));
            assert_eq!(walker.done(id, &[], &target, &mut hits), Ok(0));
        }
    }

    /// Whatever a GPU, or a script in its place, answers: no wrong find.
    #[test]
    fn a_wrong_answer_is_never_a_find() {
        let target = hunting("G?A", "");
        let scalar = key::random_scalar().unwrap();
        let right = answer(scalar, 1, &target);
        let moved = |by: u32| {
            let mut records = right.clone();
            records[0] = by;
            records
        };
        let other = answer(key::random_scalar().unwrap(), 1, &target);
        let mut high = right.clone();
        high[8] |= 1 << 31;
        let cases = [
            ("another key's y", other),
            ("a y at another position", moved((right[0] + 2) % KEYS as u32)),
            ("a position past the job", moved(KEYS as u32)),
            ("bit 255 of y set", high),
            ("half a record", right[..5].to_vec()),
        ];
        for (what, records) in cases {
            let mut walker = GpuWalker::starting_at(scalar);
            let (id, _) = walker.job(1);
            let mut hits = Vec::new();
            assert_eq!(walker.done(id, &records, &target, &mut hits), Err(Wrong), "{what}");
            assert!(hits.iter().all(|hit| verify(hit, &target)), "{what}");
        }
    }

    #[test]
    fn a_probe_passes_the_exact_answer_only() {
        let scalar = key::random_scalar().unwrap();
        let target = Target {
            hunts: vec![
                (1, Pattern::new(Kind::Account, "G?A", "").unwrap()),
                (2, Pattern::new(Kind::Account, "", "Q").unwrap()),
            ],
            ..Default::default()
        };
        let right = answer(scalar, 3, &target);
        assert!(probe(scalar, 3, &right, &target));
        assert!(!probe(scalar, 3, &[], &target), "nothing");
        assert!(!probe(scalar, 3, &right[RECORD..], &target), "one missed");
        assert!(!probe(scalar + Scalar::ONE, 3, &right, &target), "other centers");
        let mut wrong = right.clone();
        wrong[2] ^= 1 << 20;
        assert!(!probe(scalar, 3, &wrong, &target), "one wrong");
    }
}
