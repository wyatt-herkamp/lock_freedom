//! Workloads shared by the queue and stack benchmarks.

use std::{hint::black_box, thread};

use criterion::{BenchmarkId, Throughput};

use super::{Group, OPS, run_threads, thread_counts, time_after_setup};

const BATCH: u64 = 1_024;

pub trait Bag: Default + Sync {
    const NAME: &'static str;

    fn push(&self, value: u64);
    fn pop(&self) -> Option<u64>;

    fn fill(&self) {
        (0..BATCH).for_each(|i| self.push(i));
    }

    fn drain(&self) -> u64 {
        std::iter::from_fn(|| self.pop()).count() as u64
    }
}

pub fn push<B: Bag>(group: &mut Group<'_>) {
    let bag = B::default();
    group.throughput(Throughput::Elements(BATCH));
    group.bench_function(B::NAME, |b| {
        b.iter_custom(|iters| time_after_setup(iters, || bag.drain(), |_| bag.fill()))
    });
}

pub fn pop<B: Bag>(group: &mut Group<'_>) {
    let bag = B::default();
    group.throughput(Throughput::Elements(BATCH));
    group.bench_function(B::NAME, |b| {
        b.iter_custom(|iters| {
            time_after_setup(
                iters,
                || bag.fill(),
                |()| {
                    for _ in 0..BATCH {
                        black_box(bag.pop().unwrap());
                    }
                },
            )
        })
    });
}

pub fn push_pop<B: Bag>(group: &mut Group<'_>) {
    let bag = B::default();
    group.throughput(Throughput::Elements(1));
    group.bench_function(B::NAME, |b| {
        b.iter(|| {
            bag.push(black_box(1));
            bag.pop().unwrap()
        })
    });
}

/// Every thread alternates between pushing and popping.
pub fn contended_push_pop<B: Bag>(group: &mut Group<'_>) {
    for threads in thread_counts() {
        group.throughput(Throughput::Elements(threads as u64 * OPS));
        group.bench_function(BenchmarkId::new(B::NAME, threads), |b| {
            b.iter_custom(|iters| {
                let bag = B::default();
                run_threads(threads, |_| {
                    for i in 0..iters * OPS {
                        bag.push(i);
                        black_box(bag.pop());
                    }
                })
            })
        });
    }
}

pub fn contended_push<B: Bag>(group: &mut Group<'_>) {
    for threads in thread_counts() {
        group.throughput(Throughput::Elements(threads as u64 * OPS));
        group.bench_function(BenchmarkId::new(B::NAME, threads), |b| {
            b.iter_custom(|iters| {
                let bag = B::default();
                let elapsed = run_threads(threads, |_| {
                    for i in 0..iters * OPS {
                        bag.push(i);
                    }
                });
                assert_eq!(bag.drain(), threads as u64 * iters * OPS);
                elapsed
            })
        });
    }
}

/// Half of the threads only push and the other half only pop.
pub fn producer_consumer<B: Bag>(group: &mut Group<'_>) {
    for threads in thread_counts().filter(|&threads| threads >= 2) {
        group.throughput(Throughput::Elements(threads as u64 / 2 * OPS));
        group.bench_function(BenchmarkId::new(B::NAME, threads), |b| {
            b.iter_custom(|iters| {
                let bag = B::default();
                run_threads(threads, |index| {
                    for i in 0..iters * OPS {
                        if index % 2 == 0 {
                            bag.push(i);
                        } else {
                            while black_box(bag.pop()).is_none() {
                                thread::yield_now();
                            }
                        }
                    }
                })
            })
        });
    }
}
