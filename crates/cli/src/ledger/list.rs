//! `report --pdf`: a period's sales on paper, for the owner's accountant, so
//! in German. It states what was booked: the totals are `report`'s, the rows
//! are the books', and a voided sale is listed apart, with its reason.

use std::collections::{BTreeSet, HashMap};

use vanity::amount::format_xlm;
use vanity::site::{self, Network};

use super::books::{Books, Sale, Void};
use super::paper::{Font, LEFT, Paper, RIGHT, Style, lines};
use super::report::{OSS_THRESHOLD, Period, Totals};
use super::{eur_text, now, pay_to, rfc3339};

const TEXT: Style = Style(Font::Plain, 8.0, 0.0);
const BOLD: Style = Style(Font::Bold, 8.0, 0.0);
const HEAD: Style = Style(Font::Plain, 7.0, 0.4);
const CODE: Style = Style(Font::Mono, 6.5, 0.25);
const SECTION: Style = Style(Font::Bold, 10.0, 0.0);

/// Where a sale's columns stand: the number, the time and the item start
/// there, the amounts end there.
const TIME: f32 = 66.0;
/// What identifies a sale, right of its label.
const ID: f32 = TIME + 42.0;
const ITEM: f32 = 148.0;
const AMOUNTS: [(f32, &str); 6] = [
    (312.0, "Preis XLM"),
    (366.0, "EUR je XLM"),
    (416.0, "Netto EUR"),
    (446.0, "USt %"),
    (495.0, "USt EUR"),
    (RIGHT, "Brutto EUR"),
];
/// A sale's height: its line, its three identifiers and the space after.
const SALE: f32 = 43.0;

/// The PDF of `period`. A sale's number is its place in the books, voids
/// included, so it is the same in every list.
pub fn pdf(network: &'static Network, books: &Books, period: &Period) -> Result<Vec<u8>, String> {
    let voids: HashMap<String, Void> = books.voids()?.into_iter().map(|v| (v.hash.clone(), v)).collect();
    let all = books.sales()?;
    let to_date = Totals::of(
        all.iter()
            .filter(|s| !voids.contains_key(&s.hash) && period.year_to_date(&s.time)),
    )?;
    let (void, sold): (Vec<_>, Vec<_>) = (1..)
        .zip(&all)
        .filter(|(_, s)| period.holds(&s.time))
        .partition(|(_, s)| voids.contains_key(&s.hash));
    let others = books.others()?.iter().filter(|o| period.holds(&o.time)).count();

    let seller = &site::SELLER;
    let test = if network.name == "mainnet" { "" } else { " (TESTNET)" };
    let title = format!("Umsatzliste {}{test}", period.german());
    let today = rfc3339(now())?;
    let mut paper = Paper::new();

    paper.text(LEFT, Style(Font::Bold, 10.0, 0.0), seller.name);
    for line in [seller.address, &format!("UID {}", seller.vat_id), seller.email] {
        paper.down(11.0);
        paper.text(LEFT, TEXT, line);
    }
    paper.down(34.0);
    paper.text(LEFT, Style(Font::Bold, 16.0, 0.0), &title);
    paper.down(6.0);
    let (first, last) = period.days()?;
    let as_of = match books.synced()? {
        Some(at) if period.ended_by(&at) => date_time(&at),
        Some(at) => format!(
            "{}. Vorläufig: der Zeitraum ist noch nicht vollständig gebucht",
            date_time(&at)
        ),
        None => "unbekannt. Vorläufig: die Bücher nennen keinen Stand".into(),
    };
    for (term, value) in [
        ("Zeitraum", format!("{first} bis {last} (UTC)")),
        ("Bücher, Stand", as_of),
        (
            "Zahlungseingang auf",
            format!("{}, Stellar {}", pay_to(network), network.name),
        ),
        ("Erstellt am", date_time(&today)),
    ] {
        paper.down(12.0);
        paper.text(LEFT, HEAD, term);
        paper.text(126.0, TEXT, &value);
    }

    totals(&mut paper, period, &sold)?;
    paper.down(8.0);
    paper.paragraph(
        TEXT,
        11.0,
        &format!(
            "Brutto seit Jahresbeginn bis {last}: {} EUR, bei einer OSS-Schwelle von {} EUR. Das ist eine Obergrenze: \
             sie zählt jeden Verkauf, weil der Sitz der Käufer nicht bekannt ist.",
            euro(to_date.gross_eur),
            euro(OSS_THRESHOLD)
        ),
    );

    section(&mut paper, "Verkäufe", SALE + 20.0);
    if sold.is_empty() {
        paper.down(14.0);
        paper.text(LEFT, TEXT, "Keine Verkäufe im Zeitraum.");
    } else {
        columns(&mut paper);
        for (n, sale) in &sold {
            row(&mut paper, *n, sale, None);
        }
    }
    if !void.is_empty() {
        section(&mut paper, "Stornierte Verkäufe, nicht in den Summen", SALE + 32.0);
        columns(&mut paper);
        for (n, sale) in &void {
            row(&mut paper, *n, sale, voids.get(&sale.hash));
        }
    }

    section(&mut paper, "Erläuterungen", 135.0);
    for note in [
        "Verkauft werden Vanity-Adressen im Stellar-Netzwerk, bezahlt in dessen Währung XLM. „Nr.“ ist die laufende \
         Nummer in den Büchern, stornierte Verkäufe mitgezählt, und in jeder Liste dieselbe. Alle Zeiten sind UTC, auch \
         die Grenzen des Zeitraums."
            .to_string(),
        "Der Preis enthält die USt. Der Preis in EUR und die USt darin sind je Verkauf auf den Cent gerundet, netto ist \
         der Rest. Die Summen addieren diese Beträge."
            .into(),
        "Der Kurs ist der des Verkaufszeitpunkts: vom Kursorakel Reflector im Stellar-Netzwerk, sonst vom ersten Handel \
         XLM/EUR auf der Börse Kraken ab diesem Zeitpunkt. Quelle und Zeit stehen bei jedem Verkauf."
            .into(),
        "Die Käufer sind anonym, bekannt ist nur ihre Wallet. Ihr Sitz und ob sie Unternehmer sind, ist nicht erfasst."
            .into(),
        format!(
            "Jede Zahlung ist öffentlich nachprüfbar unter {}/tx/ gefolgt von der Transaktion.",
            network.explorer
        ),
        format!("Weitere Zahlungen auf diesem Konto im Zeitraum, die keine Verkäufe sind und hier nicht stehen: {others}."),
    ] {
        paper.down(3.0);
        paper.paragraph(TEXT, 11.0, &note);
    }

    let number = |range| today.get(range).and_then(|t: &str| t.parse().ok()).unwrap_or(1);
    let created = (number(0..4), number(5..7) as u8, number(8..10) as u8);
    Ok(paper.finish(&title, seller.name, &format!("{} · {title}", seller.name), created))
}

/// A heading, on a page with `room` for what follows it.
fn section(paper: &mut Paper, title: &str, room: f32) {
    paper.down(28.0);
    paper.turned(room);
    paper.text(LEFT, SECTION, title);
}

/// The sums of each month, split by VAT rate, and of the period.
fn totals(paper: &mut Paper, period: &Period, sold: &[(usize, &Sale)]) -> Result<(), String> {
    const COLUMNS: [(f32, &str); 6] = [
        (180.0, "USt %"),
        (235.0, "Verkäufe"),
        (330.0, "Brutto XLM"),
        (405.0, "Netto EUR"),
        (478.0, "USt EUR"),
        (RIGHT, "Brutto EUR"),
    ];
    let line = |paper: &mut Paper, style, label: &str, rate: &str, t: &Totals| {
        paper.down(12.0);
        paper.text(LEFT, style, label);
        let cells = [
            rate.replace('.', ","),
            t.count.to_string(),
            format_xlm(t.gross).replace('.', ","),
            euro(t.net_eur),
            euro(t.vat_eur),
            euro(t.gross_eur),
        ];
        for ((x, _), cell) in COLUMNS.iter().zip(cells) {
            paper.right(*x, style, &cell);
        }
    };
    let rates: BTreeSet<&str> = sold.iter().map(|(_, s)| s.vat_rate.as_str()).collect();
    let of = |month: Option<&str>, rate: Option<&str>| {
        Totals::of(
            sold.iter()
                .map(|(_, s)| *s)
                .filter(|s| month.is_none_or(|m| s.time.starts_with(m)) && rate.is_none_or(|r| s.vat_rate == r)),
        )
    };

    section(paper, "Summen", 80.0);
    paper.down(14.0);
    paper.text(LEFT, HEAD, "Zeitraum");
    for (x, head) in COLUMNS {
        paper.right(x, HEAD, head);
    }
    paper.down(4.0);
    paper.rule();
    let months = period.months();
    if months.len() > 1 {
        for month in &months {
            let mut empty = true;
            for rate in &rates {
                let sums = of(Some(month), Some(rate))?;
                if sums.count > 0 {
                    line(paper, TEXT, month, rate, &sums);
                    empty = false;
                }
            }
            if empty {
                line(paper, TEXT, month, "", &Totals::default());
            }
        }
        paper.down(4.0);
        paper.rule();
    }
    if rates.len() > 1 {
        for rate in &rates {
            line(paper, TEXT, "davon", rate, &of(None, Some(rate))?);
        }
    }
    let rate = if rates.len() == 1 { rates.first().copied() } else { None };
    line(paper, BOLD, "Summe", rate.unwrap_or_default(), &of(None, None)?);
    Ok(())
}

/// The header of the sales' columns.
fn columns(paper: &mut Paper) {
    paper.down(14.0);
    paper.text(LEFT, HEAD, "Nr.");
    paper.text(TIME, HEAD, "Zeit (UTC)");
    paper.text(ITEM, HEAD, "Leistung");
    for (x, head) in AMOUNTS {
        paper.right(x, HEAD, head);
    }
    paper.down(4.0);
    paper.rule();
}

/// A sale on one page: its amounts, then what identifies it on the chain,
/// and for a voided one why and when.
fn row(paper: &mut Paper, n: usize, sale: &Sale, void: Option<&Void>) {
    let why = void.map_or_else(Vec::new, |v| {
        lines(ID, TEXT, &format!("{}: {}", date_time(&v.time), v.reason))
    });
    if paper.turned(SALE + 11.0 * why.len() as f32) {
        columns(paper);
    }
    let contract = sale.kind == "C";
    paper.down(12.0);
    paper.text(LEFT, TEXT, &n.to_string());
    paper.text(TIME, TEXT, &date_time(&sale.time));
    paper.text(
        ITEM,
        TEXT,
        if contract {
            "Vertragsadresse (Salt)"
        } else {
            "Konto mit Wunschname"
        },
    );
    let amounts = [
        &sale.price_xlm,
        &sale.eur_per_xlm,
        &sale.net_eur,
        &sale.vat_rate,
        &sale.vat_eur,
        &sale.price_eur,
    ];
    for ((x, _), amount) in AMOUNTS.iter().zip(amounts) {
        paper.right(*x, TEXT, &amount.replace('.', ","));
    }
    let source = match sale.rate_source.as_str() {
        "reflector" => "Reflector",
        "kraken" => "Kraken",
        other => other,
    };
    for (term, id) in [
        ("Adresse", &sale.address),
        ("Käufer", &sale.buyer),
        ("Transaktion", &sale.hash),
    ] {
        paper.down(9.0);
        paper.text(TIME, HEAD, term);
        paper.text(ID, CODE, id);
        if term == "Adresse" {
            paper.right(RIGHT, HEAD, &format!("Kurs: {source}, {}", date_time(&sale.rate_time)));
        }
    }
    for (i, line) in why.iter().enumerate() {
        paper.down(11.0);
        if i == 0 {
            paper.text(TIME, HEAD, "Storno");
        }
        paper.text(ID, TEXT, line);
    }
    paper.down(4.0);
}

/// Cents as German EUR text: `12.345,67`.
fn euro(cents: i64) -> String {
    let text = eur_text(cents).replace('.', ",");
    let whole = text.len() - 3;
    let mut german = String::new();
    for (i, c) in text.chars().enumerate() {
        if i > 0 && i < whole && (whole - i).is_multiple_of(3) {
            german.push('.');
        }
        german.push(c);
    }
    german
}

/// `2026-11-26T12:40:33Z` as `26.11.2026 12:40:33`.
fn date_time(time: &str) -> String {
    match (time.get(..4), time.get(5..7), time.get(8..10), time.get(11..19)) {
        (Some(year), Some(month), Some(day), Some(clock)) => format!("{day}.{month}.{year} {clock}"),
        _ => time.into(),
    }
}
