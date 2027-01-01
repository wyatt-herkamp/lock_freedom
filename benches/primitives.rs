mod common;

use std::{
    hint::black_box,
    sync::{
        Mutex,
        atomic::{
            AtomicU64,
            Ordering::{AcqRel, Relaxed},
        },
    },
};

use common::{Group, compare, run_threads, thread_counts, time_after_setup};
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use lock_freedom::{owned_alloc::OwnedAlloc, removable::Removable};

const SLOTS: u64 = 65_536;

trait Slot: Default + Sync {
    const NAME: &'static str;

    fn fill(&mut self, value: u64);
    fn take(&self) -> Option<u64>;
}

impl Slot for Removable<u64> {
    const NAME: &'static str = "lock_freedom";

    fn fill(&mut self, value: u64) {
        self.replace(Some(value));
    }

    fn take(&self) -> Option<u64> {
        Removable::take(self, AcqRel)
    }
}

impl Slot for Mutex<Option<u64>> {
    const NAME: &'static str = "mutex";

    fn fill(&mut self, value: u64) {
        *self.get_mut().unwrap() = Some(value);
    }

    fn take(&self) -> Option<u64> {
        self.lock().unwrap().take()
    }
}

fn fill_take<S: Slot>(group: &mut Group<'_>) {
    let mut slot = S::default();
    group.throughput(Throughput::Elements(1));
    group.bench_function(S::NAME, |b| {
        b.iter(|| {
            black_box(&mut slot).fill(1);
            black_box(&slot).take().unwrap()
        })
    });
}

/// All threads sweep the same slots, racing for each value.
fn contended_take<S: Slot>(group: &mut Group<'_>) {
    let mut slots: Vec<S> = (0..SLOTS).map(|_| S::default()).collect();
    for threads in thread_counts() {
        group.throughput(Throughput::Elements(threads as u64 * SLOTS));
        group.bench_function(BenchmarkId::new(S::NAME, threads), |b| {
            b.iter_custom(|iters| {
                (0..iters)
                    .map(|_| {
                        slots.iter_mut().for_each(|slot| slot.fill(1));
                        let taken = AtomicU64::new(0);
                        let elapsed = run_threads(threads, |_| {
                            let count = slots.iter().filter_map(S::take).count();
                            taken.fetch_add(count as u64, Relaxed);
                        });
                        assert_eq!(taken.into_inner(), SLOTS);
                        elapsed
                    })
                    .sum()
            })
        });
    }
}

fn allocation(c: &mut Criterion) {
    const ALLOCATIONS: u64 = 1_024;

    let mut group = c.benchmark_group("owned_alloc/create_drop");
    common::configure(&mut group);
    group.throughput(Throughput::Elements(1));
    group.bench_function("lock_freedom", |b| {
        b.iter(|| OwnedAlloc::new(black_box(1_u64)))
    });
    group.bench_function("box", |b| b.iter(|| Box::new(black_box(1_u64))));
    group.finish();

    let mut group = c.benchmark_group("owned_alloc/drop");
    common::configure(&mut group);
    group.throughput(Throughput::Elements(ALLOCATIONS));
    group.bench_function("lock_freedom", |b| {
        b.iter_custom(|iters| {
            time_after_setup(
                iters,
                || (0..ALLOCATIONS).map(OwnedAlloc::new).collect::<Vec<_>>(),
                drop,
            )
        })
    });
    group.bench_function("box", |b| {
        b.iter_custom(|iters| {
            time_after_setup(
                iters,
                || (0..ALLOCATIONS).map(Box::new).collect::<Vec<_>>(),
                drop,
            )
        })
    });
    group.finish();
}

fn bench(c: &mut Criterion) {
    compare!(
        c,
        "removable/fill_take",
        fill_take,
        [Removable<u64>, Mutex<Option<u64>>]
    );
    compare!(
        c,
        "removable/contended_take",
        contended_take,
        [Removable<u64>, Mutex<Option<u64>>]
    );
    allocation(c);
}

criterion_group!(benches, bench);
criterion_main!(benches);
