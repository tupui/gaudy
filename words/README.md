# Words

`config/gaudy.toml` names the lists, and `crates/vanity/build.rs` compiles them in. Each is one word per line, A–Z and 2–7.

| File | Tier | Price | |
|---|---|---|---|
| `legendary.txt` | legendary | ×3 | about 50 icons of web3 and degen culture |
| `cool.txt` | cool | ×1.5 | slang, trading, gambling, NFT, Stellar and degen-art words |
| `plain.txt` | plain | ×1 | the EFF large wordlist, 5 letters or more |
| `deny.txt` | | never sold | our own names, exchanges, stablecoins, wallets, chains, Stellar projects, brands, people, memecoins, phishing bait |

- **Duplicates.** A word listed twice keeps one place: the deny list wins, then the higher tier. Words outside every list price as plain.
- **Short words.** Words under 4 letters are left out: the price table starts at 4 letters, and a 3-letter word turns up every 32,768 keys.
- **The deny list** matches its words anywhere in a hunted pattern, and at characters 1 and 2 of a find.

## plain.txt

`plain.txt` is built from the [EFF large wordlist](https://www.eff.org/dice) (`eff_large_wordlist.txt`, 7,776 words; SHA-256 `addd3553…996b903e`). Its 7,223 words of 5 letters or more are kept, in upper case:

```bash
cut -f2 eff_large_wordlist.txt | grep -E '^[a-z]{5,}$' | tr a-z A-Z > words/plain.txt
```

The EFF wordlists are published by the Electronic Frontier Foundation under the [Creative Commons Attribution 4.0 International](https://creativecommons.org/licenses/by/4.0/) licence ([eff.org/copyright](https://www.eff.org/copyright)). This file and the Terms carry the attribution and the change.
