# The grinding

This document explains how an address is found: how rare a word is, how the
server looks for words, and how the feed and hunts share the work.

## Address layout

A Stellar address is the base32 encoding of 35 bytes: a version byte, a
32-byte payload and a 2-byte checksum. That is 280 bits, or exactly 56
characters of 5 bits each. The version byte gives the first character, `G`
for an account and `C` for a contract. The second character is made of 3
zero bits and the 2 top bits of the payload, so it is always A, B, C or D.

The characters up to 50 depend on the payload alone. The last characters also
depend on the checksum. For an account, the payload is the public key, and
character 51 holds the sign bit of the curve point. Hence a word at the start
of an account address is cheap to test, while a word at its end needs the
full key.

## Rarity

A match that fixes `bits` bits takes on average `2^bits` tries to find. Each
fixed character adds 5 bits, except the second character, which adds 2. The
rarity of a match is called its score, in bits.

| Match | Bits | Letters |
|---|---:|---:|
| `G?MOON…` | 20 | 4 |
| `GDEGEN…` | 22 | 5 |
| `G?DEGEN…` | 25 | 5 |
| `GALAXY…` | 22 | 5 |
| `…MOON` | 20 | 4 |

The price counts letters instead of bits, with the second character as a full
letter. The number of letters is the score divided by 5, rounded up. The
reasons are given in the [README](../README.md#pricing).

## The word index

The feed looks for the words of `words/degen.txt` and of `WORD_FILES`, with at
least `MIN_WORD_LEN` letters. A word can sit at three places in a prefix:

- right after the version letter, using it, when the word starts with `G`
  (resp. `C`) followed by A–D, as `GALAXY…`,
- at character 1, when the word starts with A–D, as `GDEGEN…`,
- at character 2, after any A–D character, as `GAMOON…`.

The first two read from the top. A contract address is also checked for a
word at its end. An account address is not, since this would need the full
key of every candidate.

The kernels only ask a cheap question for each candidate: can a word start
here? This is two bitmaps of 2^20 bits, indexed by the first four characters
at positions 1 and 2. The full search runs on the few candidates that pass.

A hit is shown in the feed when one of its words has at least `MIN_SCORE`
bits (30 by default, 6 letters after the first two characters), or at least
`MIN_SCORE_ANCHORED` bits when it reads from the top (22 by default, 5
letters).

## Kernels

The usual way to make a Stellar key is to hash a random seed into a scalar.
The grinder works on the scalar directly. It starts from a random scalar and
adds 1 at each step, which adds the base point to the public key. A batch of
points shares a single field inversion. The fast kernel (`crates/fast`) does
this in affine coordinates with fiat-crypto field operations, for about 5.5
field multiplications per candidate. The reference kernel (`g_ref`) uses
dalek's public API and serves as the oracle in the tests.

A walked scalar cannot be exported as an `S…` secret. This is not needed,
since the key signs the sale transaction once and is then dropped.

A contract address is `sha256` of the network id, the deployer and a 32-byte
salt. The first 64-byte block of the hash holds no salt byte, so the kernel
computes it once. Each candidate then costs one SHA-256 compression.

| Kernel | Keys per second, one M1 core | With the word index |
|---|---:|---:|
| Account, reference | 3.66 M | 3.66 M |
| Account, fast | 12.1 M | 11.7 M |
| Contract salt | 48.6 M | 46.5 M |

These numbers come from `make bench`. The server runs `THREADS` threads on
the account feed, all cores but two by default.

Every hit is derived again the slow way before it leaves the grinder
(`grind::verify`). An account hit is checked by computing its public key and
signing with it. A salt is checked by hashing it again with the deployer and
network of the session. Hence a kernel bug can lose hits, but it can never
sell a wrong key.

## The feed

The account feed is shared by every visitor. Its threads run all the time
and send the hits they find to the shop. The shop keeps up to 5,000 hits in
memory for 30 minutes at most. The same word sits in the shop at most 3
times at once. Every 250 ms, the 3 most expensive new hits are announced to
every open page. A new page first receives its own unbought hunt hits, then
the 10 most expensive hits on sale.

A contract address depends on the deployer. Hence each visitor in contract
mode gets their own grinder, on 2 threads, for their own deployer. It stops
when the page closes or after 15 minutes.

With the bundled words and 40 million account keys per second, the feed
finds the following on average.

| Words | Hits per second |
|---|---:|
| 5 letters from the top (33 words) | about 300 |
| 6 letters after the first two characters (35 words) | about 1.3 |
| 6 letters from the top (11 words) | about 3 |
| 7 letters after the first two characters (11 words) | one every 80 s |
| 7 letters from the top (3 words) | one every 36 s |

## Hunts

A buyer can ask for a pattern of their own (`POST /hunt`), with `?` for any
character. The pattern joins the matcher of the running grinder, so a hunt
costs no extra thread. The page first asks for a quote (`POST /hunt/quote`),
which gives the bits, the expected time and the price without starting
anything.

A hunt is refused when its expected time is above `HUNT_ETA_CAP_SECS`, 600
seconds by default. A session runs 3 hunts at most. A hunt keeps going after
its first find and stops after 20 finds, when the buyer stops it, or after
twice the time cap. Its finds go to the buyer's page only.
