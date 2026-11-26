//! `vanity`: the drop server and a command-line grinder.

mod api;
mod app;
mod config;
mod core;
mod engine;
mod oracle;
mod orders;
mod pricing;
mod rpc;
mod store;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use clap::{Parser, Subcommand, ValueEnum};
use vanity::contract::{Deployer, SaltWalker, network_id};
use vanity::grind::{Grinder, Secret, Target};
use vanity::layout::{Kind, Pattern};
use vanity_fast::FastWalker;

#[derive(Parser)]
#[command(name = "vanity", about = "Vanity Stellar addresses: the drop server and a grinder")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, ValueEnum)]
enum KindArg {
    G,
    C,
}

#[derive(Subcommand)]
enum Command {
    /// Run the server (settings from the environment and `.env`).
    Serve,
    /// Grind for a pattern and print matches. A `G` match prints only the
    /// address: a walked scalar cannot be exported. A `C` match prints its salt.
    Grind {
        #[arg(long, value_enum)]
        kind: KindArg,
        #[arg(long, default_value = "")]
        prefix: String,
        #[arg(long, default_value = "")]
        suffix: String,
        /// Deployer (`G...` or `C...`), required for `--kind c`.
        #[arg(long)]
        deployer: Option<String>,
        /// `testnet` (default) or `mainnet`, for `--kind c`.
        #[arg(long, default_value = "testnet")]
        network: String,
        /// Stop after this many matches (0 keeps going).
        #[arg(long, default_value_t = 1)]
        count: usize,
        #[arg(long)]
        threads: Option<usize>,
    },
}

#[tokio::main]
async fn main() {
    let result = match Cli::parse().command {
        Command::Serve => serve().await,
        Command::Grind {
            kind,
            prefix,
            suffix,
            deployer,
            network,
            count,
            threads,
        } => grind(kind, &prefix, &suffix, deployer, &network, count, threads).await,
    };
    if let Err(e) = result {
        eprintln!("vanity: {e}");
        std::process::exit(1);
    }
}

async fn serve() -> Result<(), String> {
    let config = config::Config::from_env()?;
    let port = config.port;
    let network = config.network.name();
    let app = app::start(config).await?;
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
        .await
        .map_err(|e| format!("port {port}: {e}"))?;
    eprintln!("vanity: serving {network} on http://localhost:{port}");
    axum::serve(listener, api::router(app))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .map_err(|e| e.to_string())
}

async fn grind(
    kind: KindArg,
    prefix: &str,
    suffix: &str,
    deployer: Option<String>,
    network: &str,
    count: usize,
    threads: Option<usize>,
) -> Result<(), String> {
    let threads = threads.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
    let kind = match kind {
        KindArg::G => Kind::Account,
        KindArg::C => Kind::Contract,
    };
    let pattern = Pattern::new(kind, prefix, suffix).map_err(|e| e.to_string())?;
    eprintln!("looking for {} bits, about 2^{} tries", pattern.bits(), pattern.bits());
    let (deployer, id) = if kind == Kind::Contract {
        let deployer = deployer
            .as_deref()
            .and_then(Deployer::parse)
            .ok_or("--deployer must be a G or C address")?;
        let passphrase = match network {
            "testnet" => config::TESTNET_PASSPHRASE,
            "mainnet" => config::MAINNET_PASSPHRASE,
            other => return Err(format!("--network is testnet or mainnet, not '{other}'")),
        };
        (Some(deployer), network_id(passphrase))
    } else {
        (None, [0u8; 32])
    };
    let target: Arc<dyn vanity::grind::Matcher> = Arc::new(Target {
        words: None,
        min_score: 0,
        min_score_anchored: 0,
        hunts: vec![(1, pattern)],
        scope: deployer.map(|d| (d, id)),
    });
    let found = Arc::new(AtomicUsize::new(0));
    let sink = {
        let found = found.clone();
        move |hit: vanity::grind::Hit| {
            if count != 0 && found.load(Ordering::SeqCst) >= count {
                return false;
            }
            match &hit.secret {
                Secret::Salt { salt, deployer, .. } => {
                    println!(
                        "{} salt={} deployer={}",
                        hit.address,
                        hex::encode(salt),
                        deployer.address()
                    );
                }
                Secret::Scalar(_) => println!("{}", hit.address),
            }
            found.fetch_add(1, Ordering::SeqCst);
            true
        }
    };
    let grinder = match kind {
        Kind::Account => Grinder::start(threads, target, || Box::new(FastWalker::new(256)), sink),
        Kind::Contract => {
            let deployer = deployer.ok_or("--deployer must be a G or C address")?;
            Grinder::start(
                threads,
                target,
                move || Box::new(SaltWalker::new(id, deployer, 4096)),
                sink,
            )
        }
    };
    if kind == Kind::Account {
        eprintln!("a G match prints only its address: the walked key cannot be exported (the server sells it)");
    }
    while !grinder.is_stopped() && (count == 0 || found.load(Ordering::SeqCst) < count) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    eprintln!("{} candidates tried", grinder.total());
    Ok(())
}
