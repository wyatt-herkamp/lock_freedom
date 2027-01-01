mod common;

use std::{collections::HashSet, hint::black_box, sync::RwLock, time::Duration};

use common::{
    FixedHasher, Group, OPS, XorShift, compare, run_threads, shuffled, thread_counts,
    time_after_setup,
};
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use dashmap::DashSet;
use lock_freedom::set::Set;

const SIZE: u64 = 1_024;
const SHARED_ELEMENTS: u64 = 16_384;

type LockFreedom = Set<u64, FixedHasher>;
type Dash = DashSet<u64, FixedHasher>;
type Locked = RwLock<HashSet<u64, FixedHasher>>;

trait ConcurrentSet: Default + Sync {
    const NAME: &'static str;

    fn contains(&self, element: u64) -> bool;
    fn insert(&self, element: u64);
    fn remove(&self, element: u64);
    fn sum(&self) -> u64;

    fn insert_all(&self, elements: &[u64]) {
        for &element in elements {
            self.insert(element);
        }
    }

    fn remove_all(&self, elements: &[u64]) {
        for &element in elements {
            self.remove(element);
        }
    }
}

impl ConcurrentSet for LockFreedom {
    const NAME: &'static str = "lock_freedom";

    fn contains(&self, element: u64) -> bool {
        Set::contains(self, &element)
    }

    fn insert(&self, element: u64) {
        let _ = Set::insert(self, element);
    }

    fn remove(&self, element: u64) {
        Set::remove(self, &element);
    }

    fn sum(&self) -> u64 {
        self.iter().map(|element| *element).sum()
    }
}

impl ConcurrentSet for Dash {
    const NAME: &'static str = "dashmap";

    fn contains(&self, element: u64) -> bool {
        DashSet::contains(self, &element)
    }

    fn insert(&self, element: u64) {
        DashSet::insert(self, element);
    }

    fn remove(&self, element: u64) {
        DashSet::remove(self, &element);
    }

    fn sum(&self) -> u64 {
        self.iter().map(|element| *element).sum()
    }
}

impl ConcurrentSet for Locked {
    const NAME: &'static str = "rwlock";

    fn contains(&self, element: u64) -> bool {
        self.read().unwrap().contains(&element)
    }

    fn insert(&self, element: u64) {
        self.write().unwrap().insert(element);
    }

    fn remove(&self, element: u64) {
        self.write().unwrap().remove(&element);
    }

    fn sum(&self) -> u64 {
        self.read().unwrap().iter().sum()
    }
}

/// Benchmarks `routine`, passing the set, its elements in random order and the
/// iteration count.
fn single_threaded<S: ConcurrentSet>(
    group: &mut Group<'_>,
    routine: impl Fn(&S, &[u64], u64) -> Duration,
) {
    let set = S::default();
    let elements = shuffled(0..SIZE);
    group.throughput(Throughput::Elements(SIZE));
    group.bench_function(S::NAME, |b| {
        b.iter_custom(|iters| routine(&set, &elements, iters))
    });
}

fn insert<S: ConcurrentSet>(group: &mut Group<'_>) {
    single_threaded::<S>(group, |set, elements, iters| {
        time_after_setup(
            iters,
            || set.remove_all(elements),
            |()| set.insert_all(elements),
        )
    });
}

fn contains_hit<S: ConcurrentSet>(group: &mut Group<'_>) {
    single_threaded::<S>(group, |set, elements, iters| {
        set.insert_all(elements);
        time_after_setup(
            iters,
            || (),
            |()| {
                for &element in elements {
                    assert!(black_box(set.contains(element)));
                }
            },
        )
    });
}

fn contains_miss<S: ConcurrentSet>(group: &mut Group<'_>) {
    single_threaded::<S>(group, |set, elements, iters| {
        set.insert_all(elements);
        time_after_setup(
            iters,
            || (),
            |()| {
                for &element in elements {
                    assert!(!black_box(set.contains(element + SIZE)));
                }
            },
        )
    });
}

fn remove<S: ConcurrentSet>(group: &mut Group<'_>) {
    single_threaded::<S>(group, |set, elements, iters| {
        time_after_setup(
            iters,
            || set.insert_all(elements),
            |()| set.remove_all(elements),
        )
    });
}

fn iterate<S: ConcurrentSet>(group: &mut Group<'_>) {
    single_threaded::<S>(group, |set, elements, iters| {
        set.insert_all(elements);
        time_after_setup(
            iters,
            || (),
            |()| {
                black_box(set.sum());
            },
        )
    });
}

/// `READS` percent of operations are lookups; the rest are split evenly
/// between inserts and removes, which keeps the set about half full.
fn contended<S: ConcurrentSet, const READS: u64>(group: &mut Group<'_>) {
    for threads in thread_counts() {
        let initial = shuffled(0..SHARED_ELEMENTS / 2);
        group.throughput(Throughput::Elements(threads as u64 * OPS));
        group.bench_function(BenchmarkId::new(S::NAME, threads), |b| {
            b.iter_custom(|iters| {
                let set = S::default();
                set.insert_all(&initial);
                run_threads(threads, |index| {
                    let mut rng = XorShift::new(index as u64);
                    for _ in 0..iters * OPS {
                        let random = rng.next();
                        let element = random % SHARED_ELEMENTS;
                        let choice = (random >> 32) % 200;
                        if choice < READS * 2 {
                            black_box(set.contains(element));
                        } else if choice % 2 == 0 {
                            set.insert(element);
                        } else {
                            set.remove(element);
                        }
                    }
                })
            })
        });
    }
}

fn read_90<S: ConcurrentSet>(group: &mut Group<'_>) {
    contended::<S, 90>(group);
}

fn read_50<S: ConcurrentSet>(group: &mut Group<'_>) {
    contended::<S, 50>(group);
}

fn bench(c: &mut Criterion) {
    compare!(c, "set/insert", insert, [LockFreedom, Dash, Locked]);
    compare!(
        c,
        "set/contains_hit",
        contains_hit,
        [LockFreedom, Dash, Locked]
    );
    compare!(
        c,
        "set/contains_miss",
        contains_miss,
        [LockFreedom, Dash, Locked]
    );
    compare!(c, "set/remove", remove, [LockFreedom, Dash, Locked]);
    compare!(c, "set/iterate", iterate, [LockFreedom, Dash, Locked]);
    compare!(
        c,
        "set/contended_read_90",
        read_90,
        [LockFreedom, Dash, Locked]
    );
    compare!(
        c,
        "set/contended_read_50",
        read_50,
        [LockFreedom, Dash, Locked]
    );
}

criterion_group!(benches, bench);
criterion_main!(benches);
