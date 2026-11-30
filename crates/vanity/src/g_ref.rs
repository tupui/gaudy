//! The reference `G` kernel, on curve25519-dalek's public API only.
//!
//! Each step adds `B` to the point and 1 to the scalar; a batch is
//! compressed with one batch inversion. It is the oracle for faster kernels.

use curve25519_dalek::{constants::ED25519_BASEPOINT_POINT, edwards::EdwardsPoint, scalar::Scalar};

use crate::grind::{Hit, Matcher, Secret, Walker};
use crate::key::{self, VanityKey};
use crate::layout::{self, Kind};

const RESEED_AFTER: u64 = 1 << 32;

pub struct RefWalker {
    scalar: Scalar,
    point: EdwardsPoint,
    batch: usize,
    walked: u64,
    points: Vec<EdwardsPoint>,
}

impl RefWalker {
    pub fn new(batch: usize) -> Self {
        let scalar = key::random_scalar().expect("OS randomness");
        Self::starting_at(scalar, batch)
    }

    /// A walker from a known scalar, for tests against other kernels.
    pub fn starting_at(scalar: Scalar, batch: usize) -> Self {
        Self {
            scalar,
            point: EdwardsPoint::mul_base(&scalar),
            batch: batch.max(1),
            walked: 0,
            points: Vec::new(),
        }
    }

    fn reseed(&mut self) {
        *self = Self::new(self.batch);
    }

    /// Compressed keys of the next `n` scalars, advancing the walk.
    pub fn next_keys(&mut self, n: usize) -> Vec<[u8; 32]> {
        let mut points = Vec::with_capacity(n);
        for _ in 0..n {
            points.push(self.point);
            self.point += ED25519_BASEPOINT_POINT;
        }
        self.scalar += Scalar::from(n as u64);
        EdwardsPoint::compress_batch_alloc(&points)
            .into_iter()
            .map(|c| c.to_bytes())
            .collect()
    }
}

impl Walker for RefWalker {
    fn batch(&mut self, matcher: &dyn Matcher, hits: &mut Vec<Hit>) -> u64 {
        self.points.clear();
        let mut point = self.point;
        for _ in 0..self.batch {
            self.points.push(point);
            point += ED25519_BASEPOINT_POINT;
        }
        let mut reseed = false;
        for (j, compressed) in EdwardsPoint::compress_batch_alloc(&self.points).iter().enumerate() {
            let payload = compressed.to_bytes();
            if !matcher.want(layout::head(Kind::Account, &payload), None) {
                continue;
            }
            let address = layout::encode(Kind::Account, &payload);
            if let Some(found) = matcher.check(&address) {
                let key = VanityKey::new(self.scalar + Scalar::from(j as u64)).expect("OS randomness");
                hits.push(Hit {
                    kind: Kind::Account,
                    payload,
                    address: String::from_utf8(address.to_vec()).expect("ASCII"),
                    secret: Box::new(Secret::Scalar(key)),
                    found,
                });
                reseed = true;
            }
        }
        self.point = point;
        self.scalar += Scalar::from(self.batch as u64);
        self.walked += self.batch as u64;
        if reseed || self.walked >= RESEED_AFTER {
            self.reseed();
        }
        self.batch as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grind::{Target, verify};
    use crate::layout::Pattern;

    #[test]
    fn next_keys_are_the_walked_scalars() {
        let start = key::random_scalar().unwrap();
        let mut walker = RefWalker::starting_at(start, 64);
        let keys = walker.next_keys(100);
        for (j, k) in keys.iter().enumerate() {
            assert_eq!(*k, key::public_of(&(start + Scalar::from(j as u64))));
        }
    }

    #[test]
    fn finds_and_verifies_a_short_prefix() {
        let target = Target {
            hunts: vec![(7, Pattern::new(Kind::Account, "G?AB", "").unwrap())],
            ..Default::default()
        };
        let mut walker = RefWalker::new(256);
        let mut hits = Vec::new();
        while hits.is_empty() {
            walker.batch(&target, &mut hits);
        }
        let hit = &hits[0];
        assert!(hit.address[2..].starts_with("AB"));
        assert_eq!(hit.found.hunt, Some(7));
        assert!(verify(hit, &target));
    }

    #[test]
    fn verify_refuses_relabelled_and_wrong_kind_hits() {
        let target = Target {
            hunts: vec![(7, Pattern::new(Kind::Account, "G?A", "").unwrap())],
            ..Default::default()
        };
        let mut walker = RefWalker::new(256);
        let mut hits = Vec::new();
        while hits.is_empty() {
            walker.batch(&target, &mut hits);
        }
        let mut hit = hits.remove(0);
        assert!(verify(&hit, &target));
        hit.found.hunt = Some(999);
        assert!(!verify(&hit, &target));
        hit.found.hunt = Some(7);
        let contract_target = Target {
            hunts: vec![(7, Pattern::new(Kind::Contract, "C?A", "").unwrap())],
            ..Default::default()
        };
        assert!(!verify(&hit, &contract_target));
    }
}
