//! What a campaign's token records of the address it came with: one word the
//! address spells, the work it took and the word's tier.
//!
//! The card shows it and the campaign's server mints it, both from here and
//! both through [`Target::appraise`], so the token is what the card showed.
//! It reads the span that sets the price. A listed word wins over a hunt it
//! ties with, so `GDEGEN` claims DEGEN.
//!
//! A hunt's word is what the buyer typed, as the address spells it. That is
//! the typed word without the kind letter and wildcard in front (`G?MOON` is
//! MOON) and without wildcards at its ends. The pattern alone cannot say: a
//! hunt for MOON behind a picked A and one for AMOON are both `GAMOON`.

use thiserror::Error;

use crate::grind::Target;
use crate::layout::{ANY, Kind, LEN, Pattern, PatternError, letters};
use crate::quote::{QuoteError, quote, sample};
use crate::words::Tier;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    /// As the address spells it, in capitals.
    pub word: String,
    /// The work: [`letters`] of the bits the span fixes.
    pub letters: u32,
    pub tier: Tier,
    /// What the address costs, in stroops: [`Target::appraise`]'s.
    pub price: i64,
}

/// A hunt as the page placed it: the typed word, and the prefix or suffix
/// [`quote`] gave it.
#[derive(Clone, Copy)]
pub struct Hunt<'a> {
    pub word: &'a str,
    pub prefix: &'a str,
    pub suffix: &'a str,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ClaimError {
    #[error("not an address")]
    Address,
    #[error("the address shows nothing for sale")]
    Nothing,
    #[error("the hunt is no placement of its word")]
    Placement,
    #[error("the address does not show the hunt")]
    Unmatched,
    #[error(transparent)]
    Pattern(#[from] PatternError),
}

/// The claim of `address` as found by `hunt`, or by the feed when `None`.
pub fn claim(target: &Target, address: &[u8; LEN], hunt: Option<Hunt>) -> Result<Claim, ClaimError> {
    let kind = match address[0] {
        b'G' => Kind::Account,
        b'C' => Kind::Contract,
        _ => return Err(ClaimError::Address),
    };
    let hunted = hunt.map(|h| placed(target, kind, h)).transpose()?;
    if let Some((pattern, _)) = &hunted
        && !pattern.matches(address)
    {
        return Err(ClaimError::Unmatched);
    }
    let appraisal = target
        .appraise(address, hunted.as_ref().map(|(p, _)| p))
        .ok_or(ClaimError::Nothing)?;
    if let Some(span) = appraisal.top {
        return Ok(Claim {
            word: span.word,
            letters: letters(span.bits),
            tier: span.tier,
            price: appraisal.price,
        });
    }
    let (pattern, (from, to)) = hunted.ok_or(ClaimError::Nothing)?;
    Ok(Claim {
        word: String::from_utf8_lossy(&address[from..to]).into_owned(),
        letters: letters(pattern.bits()),
        tier: target.words.as_ref().map_or(Tier::Plain, |w| w.tier_of(&pattern)),
        price: appraisal.price,
    })
}

/// What a find of `hunt` claims, unless it also shows a dearer word: what a
/// page asks about before it grinds. A wildcard inside the word reads `0`.
pub fn hunted(target: &Target, kind: Kind, hunt: Hunt) -> Result<Claim, ClaimError> {
    let (pattern, _) = placed(target, kind, hunt)?;
    claim(target, &sample(kind, &pattern), Some(hunt))
}

/// The hunt's pattern, if [`quote`] places its word so behind some second
/// letter, and where in the address the typed word stands.
fn placed(target: &Target, kind: Kind, hunt: Hunt) -> Result<(Pattern, (usize, usize)), ClaimError> {
    let pattern = Pattern::new(kind, hunt.prefix, hunt.suffix)?;
    let quoted = |second| match quote(target, kind, hunt.word, second) {
        Ok(placements) => Ok(placements
            .iter()
            .any(|p| p.prefix == pattern.prefix() && p.suffix == pattern.suffix())),
        Err(QuoteError::Denied) => Err(ClaimError::Nothing),
        Err(QuoteError::Pattern(e)) => Err(e.into()),
    };
    let mut found = false;
    for second in b'A'..=b'D' {
        found |= quoted(second)?;
    }
    if !found {
        return Err(ClaimError::Placement);
    }
    // The typed word ends the prefix (a word typed with its kind letter is
    // the whole prefix), or is the suffix.
    let typed = hunt.word.trim().len();
    let (fixed, at) = match pattern.has_suffix() {
        true => (pattern.suffix().as_bytes(), LEN - pattern.suffix().len()),
        false => (pattern.prefix().as_bytes(), 0),
    };
    let (mut from, mut to) = (at + fixed.len() - typed, at + fixed.len());
    let char_at = |i: usize| fixed[i - at];
    // The kind letter is never the word (nor a wildcard behind it, skipped below).
    if from == 0 {
        from = 1;
    }
    while from < to && char_at(from) == ANY {
        from += 1;
    }
    while to > from && char_at(to - 1) == ANY {
        to -= 1;
    }
    if from == to {
        return Err(ClaimError::Nothing);
    }
    Ok((pattern, (from, to)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quote::tests::{address_with, listing};

    fn hunt<'a>(word: &'a str, prefix: &'a str, suffix: &'a str) -> Option<Hunt<'a>> {
        Some(Hunt { word, prefix, suffix })
    }

    /// The token records the word the buyer hunted, as the address spells
    /// it, and a hunt the page could not have placed claims nothing.
    #[test]
    fn a_token_claims_the_hunted_word() {
        let target = listing(&[("DEGEN", Tier::Legendary)]);
        let read = |at, text, h| claim(&target, &address_with(Kind::Account, at, text), h);
        let word = |at, text, h| read(at, text, h).map(|c| (c.word, c.letters, c.tier));
        // A listed word, found or hunted, is itself, with its tier.
        let degen = Ok(("DEGEN".to_string(), 5, Tier::Legendary));
        assert_eq!(word(1, "DEGEN", None), degen);
        assert_eq!(word(1, "DEGEN", hunt("degen", "GDEGEN", "")), degen);
        assert_eq!(word(1, "DEGEN", hunt("GDEGEN", "GDEGEN", "")), degen);
        // MOON behind a picked A is MOON, AMOON typed is AMOON: same work.
        let moon = |typed, prefix| word(1, "AMOON", hunt(typed, prefix, ""));
        assert_eq!(moon("moon", "GAMOON"), Ok(("MOON".into(), 5, Tier::Plain)));
        assert_eq!(moon("amoon", "GAMOON"), Ok(("AMOON".into(), 5, Tier::Plain)));
        // A listed word that starts with the kind letter keeps it, hunted or found.
        let galaxy = listing(&[("GALAXY", Tier::Cool)]);
        let galaxy_word = |h| claim(&galaxy, &address_with(Kind::Account, 0, "GALAXY"), h).map(|c| c.word);
        assert_eq!(galaxy_word(None), Ok("GALAXY".to_string()));
        assert_eq!(galaxy_word(hunt("galaxy", "GALAXY", "")), Ok("GALAXY".to_string()));
        // The kind letter is never the word: typed with it, AMOON is still AMOON, or one word would earn two tokens.
        assert_eq!(moon("gamoon", "GAMOON"), Ok(("AMOON".into(), 5, Tier::Plain)));
        assert_eq!(moon("moon", "G?MOON"), Ok(("MOON".into(), 4, Tier::Plain)));
        assert_eq!(moon("G?MOON", "G?MOON"), Ok(("MOON".into(), 4, Tier::Plain)));
        assert_eq!(moon("m?on", "G?M?ON"), Ok(("MOON".into(), 3, Tier::Plain)));
        // The end of an address is its checksum's: a sample shows a suffix.
        let ends_moon = crate::quote::sample(Kind::Account, &Pattern::new(Kind::Account, "", "MOON").unwrap());
        let at_end = claim(&target, &ends_moon, hunt("moon", "", "MOON")).map(|c| (c.word, c.letters));
        assert_eq!(at_end, Ok(("MOON".into(), 4)));
        // Anything else is refused.
        assert_eq!(moon("moon", "GBMOON"), Err(ClaimError::Unmatched));
        assert_eq!(moon("on", "GAMOON"), Err(ClaimError::Placement));
        assert_eq!(
            read(1, "AMOON", hunt("moon", "GAMOON", "Q")),
            Err(ClaimError::Placement)
        );
        assert_eq!(moon("????", "G?????"), Err(ClaimError::Pattern(PatternError::Empty)));
    }
}
