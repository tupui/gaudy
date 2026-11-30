//! Candidates per second on one core: each kernel alone, on every listed
//! word, and on a hunt for a word at the end, where every candidate needs
//! its checksum.

use std::time::{Duration, Instant};

use vanity::contract::{Deployer, SaltWalker};
use vanity::grind::{Target, Walker};
use vanity::layout::{Kind, Pattern};
use vanity::site;
use vanity_fast::FastWalker;

const DEPLOYER: &str = "GAAZI4TCR3TY5OJHCTJC2A4QSY6CJWJH5IAJTGKIN2ER7LBNVKOCCWN7";

fn main() {
    let deployer = Deployer::parse(DEPLOYER).expect("a deployer");
    let kernels: [(&str, Kind, Box<dyn Walker>); 2] = [
        (
            "fast",
            Kind::Account,
            Box::new(FastWalker::new(vanity_fast::HALF_BATCH)),
        ),
        (
            "salt",
            Kind::Contract,
            Box::new(SaltWalker::new(site::TESTNET.id, deployer, 1024)),
        ),
    ];
    for (name, kind, mut walker) in kernels {
        let words = Target {
            words: Some(site::index(kind)),
            ..Default::default()
        };
        let suffix = Target {
            hunts: vec![(1, Pattern::new(kind, "", "ZZZZZZZ").expect("a pattern"))],
            ..Default::default()
        };
        for (what, target) in [("alone", Target::default()), ("words", words), ("suffix", suffix)] {
            let mut hits = Vec::new();
            let (start, mut tried) = (Instant::now(), 0);
            while start.elapsed() < Duration::from_secs(3) {
                tried += walker.batch(&target, &mut hits);
                hits.clear();
            }
            let rate = tried as f64 / start.elapsed().as_secs_f64();
            println!("{name}  {what:<6}  {:>6.1} M/s", rate / 1e6);
        }
    }
}
