//! The browser module: thin wasm-bindgen wrappers over the `vanity` core.
//!
//! For now it exports only [`Bench`], which measures the kernels inside a
//! Web Worker for the phase-1 speed gate.

use vanity::contract::{Deployer, SaltWalker, network_id};
use vanity::g_ref::RefWalker;
use vanity::grind::{Hit, Target, Walker};
use vanity::layout::Kind;
use vanity::site;
use vanity::words::{Grade, Tier, WordIndex};
use vanity_fast::FastWalker;
use wasm_bindgen::prelude::*;

const BENCH_DEPLOYER: &str = "GAAZI4TCR3TY5OJHCTJC2A4QSY6CJWJH5IAJTGKIN2ER7LBNVKOCCWN7";
const TESTNET: &str = "Test SDF Network ; September 2015";

/// One kernel on one word index, run batch by batch.
#[wasm_bindgen]
pub struct Bench {
    walker: Box<dyn Walker>,
    target: Target,
    hits: Vec<Hit>,
    found: u32,
}

#[wasm_bindgen]
impl Bench {
    /// `kernel` is `fast`, `ref` (both `G`) or `salt` (`C`). `index` is
    /// `none` (the pure kernel), `words` (the legendary, cool and deny lists)
    /// or `full` (every list, the plain one too).
    #[wasm_bindgen(constructor)]
    pub fn new(kernel: &str, index: &str) -> Result<Bench, JsError> {
        let kind = if kernel == "salt" {
            Kind::Contract
        } else {
            Kind::Account
        };
        let walker: Box<dyn Walker> = match kernel {
            "fast" => Box::new(FastWalker::new(256)),
            "ref" => Box::new(RefWalker::new(1024)),
            "salt" => {
                let deployer = Deployer::parse(BENCH_DEPLOYER).ok_or_else(|| JsError::new("bad deployer"))?;
                Box::new(SaltWalker::new(network_id(TESTNET), deployer, 1024))
            }
            other => return Err(JsError::new(&format!("unknown kernel {other}"))),
        };
        let words = match index {
            "none" => None,
            "words" => {
                let listed = site::words().filter(|(_, grade)| *grade != Grade::Word(Tier::Plain));
                Some(WordIndex::new(kind, listed, site::MIN_LEN, kind == Kind::Contract))
            }
            "full" => Some(site::index(kind)),
            other => return Err(JsError::new(&format!("unknown index {other}"))),
        };
        Ok(Bench {
            walker,
            target: Target {
                words,
                ..Default::default()
            },
            hits: Vec::new(),
            found: 0,
        })
    }

    /// Runs `batches` batches and returns how many candidates were tried.
    pub fn run(&mut self, batches: u32) -> f64 {
        let mut tried = 0u64;
        for _ in 0..batches {
            tried += self.walker.batch(&self.target, &mut self.hits);
            self.found += self.hits.len() as u32;
            self.hits.clear();
        }
        tried as f64
    }

    /// Hits reported so far.
    pub fn found(&self) -> u32 {
        self.found
    }
}

/// How this module was built: the field limbs, and `+simd` with SIMD128.
#[wasm_bindgen]
pub fn build() -> String {
    let field = if cfg!(feature = "field32") {
        "field32"
    } else {
        "field64"
    };
    let simd = if cfg!(target_feature = "simd128") { "+simd" } else { "" };
    format!("{field}{simd}")
}
