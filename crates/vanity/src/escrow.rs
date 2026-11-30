//! Sealed blobs the page holds for the module: XChaCha20-Poly1305 under the
//! module's key, a random 24-byte nonce in front, the tag at the end.
//!
//! At 24 bytes a random nonce is safe: a collision under one key is
//! negligible for any number of blobs a page will seal.

use chacha20poly1305::{AeadInOut, KeyInit, Tag, XChaCha20Poly1305, XNonce};
use thiserror::Error;

pub const NONCE_LEN: usize = 24;
pub const TAG_LEN: usize = 16;

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("the escrow does not open")]
pub struct EscrowError;

/// `nonce ‖ ciphertext ‖ tag`. The buffer is sized up front, so the copy of
/// `plaintext` it holds is encrypted in place, never left in freed memory.
pub fn seal(key: &[u8; 32], plaintext: &[u8]) -> Vec<u8> {
    let mut nonce = [0u8; NONCE_LEN];
    crate::random::fill(&mut nonce).expect("OS randomness");
    let mut sealed = Vec::with_capacity(NONCE_LEN + plaintext.len() + TAG_LEN);
    sealed.extend_from_slice(&nonce);
    sealed.extend_from_slice(plaintext);
    let tag = XChaCha20Poly1305::new(key.into())
        .encrypt_inout_detached(&XNonce::from(nonce), &[], (&mut sealed[NONCE_LEN..]).into())
        .expect("XChaCha20-Poly1305 seals up to 256 GiB");
    sealed.extend_from_slice(&tag);
    sealed
}

/// The plaintext of a blob [`seal`] made under `key`. Any other key or any
/// change to the blob fails. The caller zeroizes the plaintext after use.
pub fn open(key: &[u8; 32], sealed: &[u8]) -> Result<Vec<u8>, EscrowError> {
    let (nonce, rest) = sealed.split_at_checked(NONCE_LEN).ok_or(EscrowError)?;
    let (body, tag) = rest
        .split_at_checked(rest.len().checked_sub(TAG_LEN).ok_or(EscrowError)?)
        .ok_or(EscrowError)?;
    let nonce = XNonce::try_from(nonce).map_err(|_| EscrowError)?;
    let tag = Tag::try_from(tag).map_err(|_| EscrowError)?;
    // Decrypted only once the tag checks out, so a failure leaves ciphertext.
    let mut plaintext = body.to_vec();
    XChaCha20Poly1305::new(key.into())
        .decrypt_inout_detached(&nonce, &[], plaintext.as_mut_slice().into(), &tag)
        .map_err(|_| EscrowError)?;
    Ok(plaintext)
}
