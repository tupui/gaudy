//! The kernels alone, in this very build: how fast they are, for the speed
//! bench, and whether they are right, for `make wasm-check`.

use vanity::contract::{Deployer, SaltWalker};
use vanity::grind::{Hit, Target, Walker, verify};
use vanity::layout::{Kind, Pattern};
use vanity::site;
use vanity_fast::FastWalker;
use wasm_bindgen::prelude::*;

use crate::input;

/// `fast`, the `G` kernel, or the `C` one: `salt`, for an account to deploy,
/// or `salt-contract`, for a contract, whose salts start elsewhere.
fn kernel(name: &str) -> Result<(Kind, Box<dyn Walker>), JsValue> {
    let salts = |deployer| -> (Kind, Box<dyn Walker>) {
        let walker = SaltWalker::new(site::TESTNET.id, deployer, 1024);
        (Kind::Contract, Box::new(walker))
    };
    match name {
        "fast" => Ok((Kind::Account, Box::new(FastWalker::new(vanity_fast::HALF_BATCH)))),
        "salt" => Ok(salts(Deployer::Account([1; 32]))),
        "salt-contract" => Ok(salts(Deployer::Contract([1; 32]))),
        other => Err(input(format!("unknown kernel {other}"))),
    }
}

/// One kernel, run batch by batch.
#[wasm_bindgen]
pub struct Bench {
    walker: Box<dyn Walker>,
    target: Target,
    hits: Vec<Hit>,
}

#[wasm_bindgen]
impl Bench {
    /// `index` is `full`, every word list, as the page grinds, or `none`, the
    /// kernel alone.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, index: &str) -> Result<Bench, JsValue> {
        let (kind, walker) = kernel(name)?;
        let words = match index {
            "none" => None,
            "full" => Some(site::index(kind)),
            other => return Err(input(format!("unknown index {other}"))),
        };
        let target = Target {
            words,
            ..Default::default()
        };
        Ok(Bench {
            walker,
            target,
            hits: Vec::new(),
        })
    }

    /// Runs `batches` batches and returns how many candidates were tried.
    pub fn run(&mut self, batches: u32) -> f64 {
        let mut tried = 0;
        for _ in 0..batches {
            tried += self.walker.batch(&self.target, &mut self.hits);
            self.hits.clear();
        }
        tried as f64
    }
}

/// `batches` batches of a kernel hunting a pattern, every hit re-derived the
/// slow way: `[tried, hits, failed]`. A kernel that misses keys shows in its
/// hits, which the odds give.
#[wasm_bindgen(js_name = checkKernel)]
pub fn check_kernel(name: &str, prefix: &str, suffix: &str, batches: u32) -> Result<Vec<f64>, JsValue> {
    let (kind, mut walker) = kernel(name)?;
    let pattern = Pattern::new(kind, prefix, suffix).map_err(input)?;
    let target = Target {
        hunts: vec![(1, pattern)],
        ..Default::default()
    };
    let (mut hits, mut tried, mut total, mut failed) = (Vec::new(), 0, 0, 0);
    for _ in 0..batches {
        tried += walker.batch(&target, &mut hits);
        total += hits.len();
        failed += hits.drain(..).filter(|hit| !verify(hit, &target)).count();
    }
    Ok(vec![tried as f64, total as f64, failed as f64])
}
