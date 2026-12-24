# The grinding

This document explains how an address is found: how rare a word is, how the
visitor's browser looks for words, and how the feed and hunts share the work.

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

The feed looks for the words of the four lists in `words/`, of 4 to 20
letters: legendary, cool, plain, and denied. A word listed twice keeps one
place, denied first, then the higher tier. A word can sit at three places in
a prefix:

- right after the version letter, using it, when the word starts with `G`
  (resp. `C`) followed by A–D, as `GALAXY…`,
- at character 1, when the word starts with A–D, as `GDEGEN…`,
- at character 2, after any A–D character, as `GAMOON…`.

The first two read from the top. The feed also looks for a word at the end of
a contract address, but not of an account's, since this would need the full
key of every candidate. Once found, an address of either kind is priced for
its end too, whatever a hunt has in front of the word: `…?DEGEN` costs what
`…DEGEN` does.

The kernels only ask a cheap question for each candidate: can a word that the
feed would show start, or end, here? For a start, two bitmaps of 2^20 bits are
indexed by the first four characters at positions 1 and 2. A third one holds
the first five or six, hashed. All of it is read from the first 32 bits of the
payload, and about one key in 9,000 passes (one in 120 the first two). For the end of a contract, the last
14 bits of the payload come first, since they need no checksum. About one id in
nine passes them, and only those get their checksum and the bitmap of their
last four characters. A word too short for its tier to show is left out of the
bitmaps. It still counts in the price of a find. The full search runs on the
few candidates that pass. An address showing a denied word is never
reported.

## Kernels

The usual way to make a Stellar key is to hash a random seed into a scalar.
The grinder works on the scalar directly. It starts from a random scalar and
adds 1 at each step, which adds the base point to the public key. A batch of
points shares a single field inversion. The kernel (`crates/fast`) does this
in affine coordinates. It takes the keys in pairs `P + T` and `P - T`
around a center `P`. Multiplying each by the other's denominator, then using
the curve equation, leaves one denominator for both. A key then costs 3.5
field multiplications. The last of them is only computed in
full for a key whose first 32 bits pass the filter. Until then, 40 of its 100
limb products give those bits. `P` and `-P` share everything but a sign, so a
word at the end gets two tries per key.

On a desktop with WebGPU, the same batch also runs on the GPU
(`web/src/grind/shader.js`), for thousands of centers at a time
([browser.md](browser.md#the-gpu)).

A walked scalar cannot be exported as an `S…` secret. This is not needed,
since the key only signs sales of its own account, until one lands.

A contract address is `sha256` of the network id, the deployer and a 32-byte
salt. The first 64-byte block of the hash holds no salt byte, so the kernel
computes it once. Each candidate then costs one SHA-256 compression. In the
browser, four salts are hashed at once, from the round that reads their
counter. After a find, the next salts start from fresh random bytes, so a
salt that is sold says nothing of another.

On one M1 core, `make bench` gives 26 million account keys per second and 46
million salts. The page's speed is in [browser.md](browser.md#speed).

Every hit is derived again the slow way before it leaves the grinder
(`grind::verify`). An account hit is checked by computing its public key and
signing with it. A salt is checked by hashing it again with the deployer and
network of the session. Hence a kernel bug can lose hits, but it can never
sell a wrong key.

## The feed

Each visitor's browser grinds its own feed. The workers report what they find
every 250 ms, and the page keeps one find per window of `window_ms` (1 second):
the first whose words did not show in the last `cooldown_secs` (60 seconds). A
word shows on one row at a time. Finds the page drops are forgotten by their
worker, secrets included, and at once, since a worker holds only so many, a
hunt's included.

A find is reported when one of its words has at least as many letters as its
tier's bar in `[feed]`, 6 for all three. `gaudy rates` gives what each bar lets
through. The feed thus shows words as often as the grind finds them. On any
machine, some 93 rows in 100 are plain words, 6 cool and fewer than one
legendary; 3 or 4 are 7 letters long, and one in 800 is 8 or more. A window that
kept its best find of the hundreds it sees would show nothing but the rare
ones. Only the splash, which shows one find, takes its window's best: the
highest tier, then the highest price.

A contract address depends on the deployer. Hence contract mode grinds only
once the buyer gives a deployer, for that deployer and network alone. While a
campaign runs, the deployer is its NFT contract, and nobody types one.

## Hunts

A buyer types a word, with `?` for any character. The module quotes every
placement of it, with its bits, its price and its expected time, without
grinding anything. Picking a placement sends the pattern to every worker,
where it joins what the running grinder looks for. Every word gets the same
placements at the same prices on both kinds: at the top, behind one of A–D when
it doesn't start with one (`GAMOON…`), at character 2, and at the end. One that
starts as the kind's addresses do, as `CAMO` on a `C`, gets one more, as the
address's own first letters. A word holding a denied one is
refused. A placement whose letters in front would spell one is left out, or
goes behind the next of A–D that doesn't: `QUANTUM` is offered as `GBQUANTUM…`,
since `GAQUANTUM` shows `AQUA`.

One hunt runs at a time. It keeps going after its first find, and stops after
20 finds or when the buyer stops it. A worker's engine returns at most 16 finds
per grind call, about every 20 ms, so a hunt of a letter or two cannot flood
the page. A hunt has no time limit: it runs on the visitor's machine, as long
as they like.
