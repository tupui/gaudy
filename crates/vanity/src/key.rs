//! A vanity account key: a raw scalar walked by the grinder, not a seed.
//!
//! It can't be exported as an `S…` secret and never needs to be: it signs
//! the one handover transaction, then it is dropped.

use curve25519_dalek::{edwards::EdwardsPoint, scalar::Scalar};
use ed25519_dalek::{
    Signature, VerifyingKey,
    hazmat::{ExpandedSecretKey, raw_sign},
};
use sha2::Sha512;
use thiserror::Error;
use zeroize::Zeroize;

use crate::layout::{self, Kind};
use crate::random::{self, RandomError};

#[derive(Debug, Error)]
pub enum KeyError {
    #[error("the scalar does not match the public key")]
    Mismatch,
    #[error("signature check failed")]
    Signature,
    #[error(transparent)]
    Random(RandomError),
}

/// Compressed public key of `scalar·B`.
pub fn public_of(scalar: &Scalar) -> [u8; 32] {
    EdwardsPoint::mul_base(scalar).compress().to_bytes()
}

/// A uniformly random scalar from the OS.
pub fn random_scalar() -> Result<Scalar, KeyError> {
    let mut wide = [0u8; 64];
    random::fill(&mut wide).map_err(KeyError::Random)?;
    let scalar = Scalar::from_bytes_mod_order_wide(&wide);
    wide.zeroize();
    Ok(scalar)
}

pub struct VanityKey {
    scalar: Scalar,
    hash_prefix: [u8; 32],
    public: [u8; 32],
}

impl VanityKey {
    /// A key for `scalar`, with a fresh secret nonce prefix.
    pub fn new(scalar: Scalar) -> Result<Self, KeyError> {
        let mut hash_prefix = [0u8; 32];
        random::fill(&mut hash_prefix).map_err(KeyError::Random)?;
        Ok(Self {
            scalar,
            hash_prefix,
            public: public_of(&scalar),
        })
    }

    pub fn public(&self) -> [u8; 32] {
        self.public
    }

    pub fn address(&self) -> String {
        layout::encode_string(Kind::Account, &self.public)
    }

    /// Ed25519 signature of `message`.
    ///
    /// `raw_sign` leaks the key if given a public key that is not
    /// `scalar·B`, so that is checked first, and the result is verified
    /// before it is returned.
    pub fn sign(&self, message: &[u8]) -> Result<[u8; 64], KeyError> {
        if public_of(&self.scalar) != self.public {
            return Err(KeyError::Mismatch);
        }
        let verifying = VerifyingKey::from_bytes(&self.public).map_err(|_| KeyError::Mismatch)?;
        let expanded = ExpandedSecretKey {
            scalar: self.scalar,
            hash_prefix: self.hash_prefix,
        };
        let signature: Signature = raw_sign::<Sha512>(&expanded, message, &verifying);
        verifying
            .verify_strict(message, &signature)
            .map_err(|_| KeyError::Signature)?;
        Ok(signature.to_bytes())
    }
}

impl Drop for VanityKey {
    fn drop(&mut self) {
        self.scalar.zeroize();
        self.hash_prefix.zeroize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::Verifier;

    #[test]
    fn walked_scalars_sign() {
        let start = random_scalar().unwrap();
        for step in 0u64..20 {
            let key = VanityKey::new(start + Scalar::from(step)).unwrap();
            let message = format!("handover {step}");
            let signature = key.sign(message.as_bytes()).unwrap();
            let verifying = VerifyingKey::from_bytes(&key.public()).unwrap();
            verifying
                .verify(message.as_bytes(), &Signature::from_bytes(&signature))
                .unwrap();
            assert!(key.address().starts_with('G'));
        }
    }

    #[test]
    fn stepping_the_scalar_steps_the_point() {
        let s = random_scalar().unwrap();
        let p = EdwardsPoint::mul_base(&s);
        let b = curve25519_dalek::constants::ED25519_BASEPOINT_POINT;
        assert_eq!((p + b).compress().to_bytes(), public_of(&(s + Scalar::ONE)));
    }
}
