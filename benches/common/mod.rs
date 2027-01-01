// Every benchmark binary compiles this module but uses only part of it.
#![allow(dead_code, unused_imports, unused_macros)]

pub mod bag;

use std::{
    collections::hash_map::DefaultHasher,
    hash::BuildHasherDefault,
    sync::Barrier,
    thread,
    time::{Duration, Instant},
};

use criterion::{BenchmarkGroup, measurement::WallTime};

pub type Group<'a> = BenchmarkGroup<'a, WallTime>;

/// Operations each thread performs per Criterion iteration in contended
/// benchmarks.
pub const OPS: u64 = 1_000;

/// Unseeded, so the shape of hash-based structures is the same in every run.
pub type FixedHasher = BuildHasherDefault<DefaultHasher>;

pub type Worker<'env> = Box<dyn FnOnce() + Send + 'env>;

pub fn configure(group: &mut Group<'_>) {
    group
        .warm_up_time(Duration::from_secs(1))
        .measurement_time(Duration::from_secs(2))
        .sample_size(20);
}

/// Powers of two up to 32, limited by the available parallelism. Always
/// includes 2 so producer/consumer benchmarks can run anywhere.
pub fn thread_counts() -> impl Iterator<Item = usize> {
    let max = thread::available_parallelism().map_or(2, |n| n.get().max(2));
    [1, 2, 4, 8, 16, 32].into_iter().filter(move |&n| n <= max)
}

/// Runs each worker on its own thread and returns the time from the first one
/// starting to the last one finishing. Thread creation is not included.
pub fn run_workers(workers: Vec<Worker<'_>>) -> Duration {
    let barrier = Barrier::new(workers.len());
    let spans: Vec<_> = thread::scope(|scope| {
        let handles: Vec<_> = workers
            .into_iter()
            .map(|worker| {
                let barrier = &barrier;
                scope.spawn(move || {
                    barrier.wait();
                    let start = Instant::now();
                    worker();
                    (start, Instant::now())
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let start = spans.iter().map(|span| span.0).min().unwrap();
    let end = spans.iter().map(|span| span.1).max().unwrap();
    end - start
}

/// Runs `work` on `threads` threads, passing each its index.
pub fn run_threads(threads: usize, work: impl Fn(usize) + Sync) -> Duration {
    let work = &work;
    run_workers(
        (0..threads)
            .map(|index| Box::new(move || work(index)) as Worker<'_>)
            .collect(),
    )
}

/// Repeats `setup` (not timed) followed by `routine` (timed).
pub fn time_after_setup<T>(
    iters: u64,
    mut setup: impl FnMut() -> T,
    mut routine: impl FnMut(T),
) -> Duration {
    (0..iters)
        .map(|_| {
            let input = setup();
            let start = Instant::now();
            routine(input);
            start.elapsed()
        })
        .sum()
}

pub struct XorShift(u64);

impl XorShift {
    pub fn new(seed: u64) -> Self {
        // Spreads small seeds across all bits and avoids the all-zero state.
        Self(seed.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

pub fn shuffled(range: std::ops::Range<u64>) -> Vec<u64> {
    let mut keys: Vec<u64> = range.collect();
    let mut rng = XorShift::new(0);
    for i in (1..keys.len()).rev() {
        keys.swap(i, (rng.next() % (i as u64 + 1)) as usize);
    }
    keys
}

/// Runs `workload` for every implementation inside a single Criterion group,
/// which is what makes Criterion plot them against each other.
macro_rules! compare {
    ($c:expr, $name:expr, $workload:ident, $implementations:tt) => {
        $crate::common::compare!($c, $name, self::$workload, $implementations)
    };
    ($c:expr, $name:expr, $module:ident::$workload:ident, [$($implementation:ty),+ $(,)?]) => {{
        let mut group = $c.benchmark_group($name);
        $crate::common::configure(&mut group);
        $($module::$workload::<$implementation>(&mut group);)+
        group.finish();
    }};
}
pub(crate) use compare;
