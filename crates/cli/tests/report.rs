//! `gaudy ledger report --pdf`: the sales list the owner hands the accountant,
//! from a directory of books to the finished file. It reads no network.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use vanity::layout::{Kind, encode_string};

/// A sale of `cents`, 20% VAT inside, at `time`. `n` makes its hash.
fn sale(n: usize, time: &str, cents: i64) -> String {
    let vat = (cents * 20 + 60) / 120;
    let eur = |cents: i64| format!("{}.{:02}", cents / 100, cents % 100);
    format!(
        r#"{{"operation":"{n}","hash":"{n:064x}","time":"{time}","ledger":{n},"kind":"G","address":"G{n:055}","buyer":"GB{n:054}","price_xlm":"12","net_xlm":"10","vat_xlm":"2","vat_rate":"20","price_eur":"{}","net_eur":"{}","vat_eur":"{}","eur_per_xlm":"0.1","rate_source":"reflector","rate_time":"{time}","config_version":1}}"#,
        eur(cents),
        eur(cents - vat),
        eur(vat),
    )
}

fn report(books: &Path, period: &str, pdf: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_gaudy"))
        .args(["ledger", "--network", "testnet", "--dir"])
        .arg(books)
        .args(["report", "--period", period, "--pdf"])
        .arg(pdf)
        .output()
        .expect("gaudy runs")
}

/// The accountant files VAT from this list. So every sale of the quarter is on
/// it once, over as many pages as it takes, and none of its neighbours; its
/// sums are those of the sales that count; a voided sale stays readable with
/// its reason, outside the sums; and the list never lands among the books,
/// which are published.
#[test]
fn the_accountants_list_holds_the_quarter_and_sums_what_counts() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ledger-report");
    let _ = fs::remove_dir_all(&dir);
    let books = dir.join("books");
    fs::create_dir_all(&books).unwrap();

    // Sales 2 to 61 are the quarter's; 1 and 62 miss it by a second. Sale 40 is void.
    let mut sales = vec![sale(1, "2026-09-30T23:59:59Z", 100_000)];
    sales.push(sale(2, "2026-10-01T00:00:00Z", 1_001));
    sales.extend((3..=60).map(|n| sale(n, &format!("2026-11-{:02}T12:00:00Z", n % 30 + 1), 1_001)));
    sales.push(sale(61, "2026-12-31T23:59:59Z", 1_001));
    sales.push(sale(62, "2027-01-01T00:00:00Z", 100_000));
    let void = format!(
        r#"{{"hash":"{:064x}","reason":"Refunded on 1 December","time":"2026-12-01T00:00:00Z"}}"#,
        40
    );
    let testnet = vanity::site::TESTNET;
    let cursor = format!(
        r#"{{"network":"testnet","pay_to":"{}","cursor":"62"}}"#,
        encode_string(Kind::Account, &testnet.pay_to)
    );
    fs::write(books.join("sales.jsonl"), sales.join("\n")).unwrap();
    fs::write(books.join("voids.jsonl"), void).unwrap();
    fs::write(books.join("cursor.json"), cursor).unwrap();
    fs::write(books.join("synced"), "2027-01-01T06:00:00Z\n").unwrap();

    let file = dir.join("quarter.pdf");
    let run = report(&books, "2026-Q4", &file);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    // The pages' text is uncompressed.
    let text: String = fs::read(&file).unwrap().into_iter().map(char::from).collect();
    let times = |n: usize| text.matches(&format!("({n:064x})")).count();
    for n in 2..=61 {
        assert_eq!(times(n), 1, "sale {n}");
    }
    assert_eq!((times(1), times(62)), (0, 0), "a neighbour's sale");
    assert!(text.contains("/Count ") && !text.contains("/Count 1\n"), "one page");

    // 59 sales of 10.01 EUR, each with 1.67 EUR of VAT, and not the void one's too.
    for (sum, with_void) in [("590,59", "600,60"), ("492,06", "500,40"), ("98,53", "100,20")] {
        assert!(text.contains(&format!("({sum})")), "{sum} is not summed");
        assert!(
            !text.contains(&format!("({with_void})")),
            "{with_void} counts the void sale"
        );
    }
    assert!(text.contains("Refunded on 1 December"), "why it is void");

    let among = report(&books, "2026-Q4", &books.join("quarter.pdf"));
    assert!(!among.status.success() && !books.join("quarter.pdf").exists());
}
