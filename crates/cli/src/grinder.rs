//! Kernels on threads, for the command line.

use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use std::thread::JoinHandle;

use vanity::grind::{Hit, Matcher, Walker, verify};

/// Walkers on threads, sharing one matcher.
pub struct Grinder {
    stop: Arc<AtomicBool>,
    total: Arc<AtomicU64>,
    threads: Vec<JoinHandle<()>>,
}

impl Grinder {
    /// `sink` receives verified hits; returning `false` stops the grinder.
    pub fn start(
        threads: usize,
        matcher: Arc<dyn Matcher>,
        make: impl Fn() -> Box<dyn Walker> + Send + Sync + 'static,
        sink: impl Fn(Hit) -> bool + Send + Sync + 'static,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let total = Arc::new(AtomicU64::new(0));
        let make = Arc::new(make);
        let sink = Arc::new(sink);
        let threads = (0..threads.max(1))
            .map(|_| {
                let (stop, total, matcher, make, sink) =
                    (stop.clone(), total.clone(), matcher.clone(), make.clone(), sink.clone());
                std::thread::spawn(move || {
                    let mut walker = make();
                    let mut hits = Vec::new();
                    while !stop.load(Ordering::Relaxed) {
                        total.fetch_add(walker.batch(&*matcher, &mut hits), Ordering::Relaxed);
                        for hit in hits.drain(..) {
                            if !verify(&hit, &*matcher) {
                                eprintln!(
                                    "gaudy: kernel reported {} which fails re-derivation; dropped",
                                    hit.address
                                );
                            } else if !sink(hit) {
                                stop.store(true, Ordering::Relaxed);
                            }
                        }
                    }
                })
            })
            .collect();
        Self { stop, total, threads }
    }

    /// Candidates tried so far.
    pub fn total(&self) -> u64 {
        self.total.load(Ordering::Relaxed)
    }

    pub fn is_stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for Grinder {
    fn drop(&mut self) {
        self.stop();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}
