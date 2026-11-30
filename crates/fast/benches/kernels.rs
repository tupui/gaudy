//! Candidates per second for the three kernels, on a matcher that rejects
//! every head (the pure kernel) and on every listed word.

use std::hint::black_box;
use std::time::{Duration, Instant};

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use vanity::contract::{Deployer, SaltWalker, network_id};
use vanity::g_ref::RefWalker;
use vanity::grind::{Matcher, Target, Walker};
use vanity::layout::{Kind, Pattern};
use vanity::site;
use vanity_fast::FastWalker;

const DEPLOYER: &str = "GAAZI4TCR3TY5OJHCTJC2A4QSY6CJWJH5IAJTGKIN2ER7LBNVKOCCWN7";

fn kernels() -> Vec<(&'static str, Box<dyn Walker>)> {
    let deployer = Deployer::parse(DEPLOYER).expect("valid deployer");
    let network = network_id("Test SDF Network ; September 2015");
    vec![
        ("ref", Box::new(RefWalker::new(1024))),
        ("fast", Box::new(FastWalker::new(vanity_fast::HALF_BATCH))),
        ("salt", Box::new(SaltWalker::new(network, deployer, 1024))),
    ]
}

fn matchers() -> Vec<(&'static str, Target)> {
    vec![
        ("pure", Target::default()),
        (
            "words",
            Target {
                words: Some(site::index(Kind::Account)),
                ..Default::default()
            },
        ),
        (
            // A hunt for a word at the end: every candidate needs its checksum.
            "suffix",
            Target {
                hunts: vec![(1, Pattern::new(Kind::Account, "", "ZZZZZZZ").expect("valid"))],
                ..Default::default()
            },
        ),
    ]
}

fn keys_per_second(walker: &mut dyn Walker, matcher: &dyn Matcher) -> f64 {
    let mut hits = Vec::new();
    let (start, mut tried) = (Instant::now(), 0u64);
    while start.elapsed() < Duration::from_secs(2) {
        tried += walker.batch(matcher, &mut hits);
        hits.clear();
    }
    tried as f64 / start.elapsed().as_secs_f64()
}

fn bench(c: &mut Criterion) {
    for (matcher_name, matcher) in matchers() {
        let mut group = c.benchmark_group(matcher_name);
        for (name, mut walker) in kernels() {
            let mut hits = Vec::new();
            let per_batch = walker.batch(&matcher, &mut hits);
            hits.clear();
            group.throughput(Throughput::Elements(per_batch));
            group.bench_function(name, |b| {
                b.iter(|| {
                    black_box(walker.batch(&matcher, &mut hits));
                    hits.clear();
                })
            });
        }
        group.finish();
    }
    for (matcher_name, matcher) in matchers() {
        for (name, mut walker) in kernels() {
            let rate = keys_per_second(&mut *walker, &matcher);
            println!("keys/s per core  {matcher_name:>6}  {name:>4}  {:>7.3} M", rate / 1e6);
        }
    }
}

criterion_group!(benches, bench);
criterion_main!(benches);
