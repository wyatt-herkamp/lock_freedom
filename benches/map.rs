mod common;

use std::{collections::HashMap, hint::black_box, sync::RwLock};

use common::{
    FixedHasher, Group, OPS, XorShift, compare, run_threads, shuffled, thread_counts,
    time_after_setup,
};
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use dashmap::DashMap;
use lock_freedom::map::{Map, Removed};

const SIZES: [u64; 2] = [1_024, 65_536];
const SHARED_KEYS: u64 = 16_384;
const HOT_KEYS: u64 = 16;

type LockFreedom = Map<u64, u64, FixedHasher>;
type Dash = DashMap<u64, u64, FixedHasher>;
type Locked = RwLock<HashMap<u64, u64, FixedHasher>>;

trait ConcurrentMap: Default + Sync {
    const NAME: &'static str;

    fn get(&self, key: u64) -> Option<u64>;
    fn insert(&self, key: u64, value: u64);
    fn remove(&self, key: u64);
    fn sum(&self) -> u64;

    fn insert_all(&self, keys: &[u64]) {
        for &key in keys {
            self.insert(key, key);
        }
    }

    fn remove_all(&self, keys: &[u64]) {
        for &key in keys {
            self.remove(key);
        }
    }
}

impl ConcurrentMap for LockFreedom {
    const NAME: &'static str = "lock_freedom";

    fn get(&self, key: u64) -> Option<u64> {
        Map::get(self, &key).map(|entry| *entry.val())
    }

    fn insert(&self, key: u64, value: u64) {
        Map::insert(self, key, value);
    }

    fn remove(&self, key: u64) {
        Map::remove(self, &key);
    }

    fn sum(&self) -> u64 {
        self.iter().map(|entry| *entry.val()).sum()
    }
}

impl ConcurrentMap for Dash {
    const NAME: &'static str = "dashmap";

    fn get(&self, key: u64) -> Option<u64> {
        DashMap::get(self, &key).map(|entry| *entry.value())
    }

    fn insert(&self, key: u64, value: u64) {
        DashMap::insert(self, key, value);
    }

    fn remove(&self, key: u64) {
        DashMap::remove(self, &key);
    }

    fn sum(&self) -> u64 {
        self.iter().map(|entry| *entry.value()).sum()
    }
}

impl ConcurrentMap for Locked {
    const NAME: &'static str = "rwlock";

    fn get(&self, key: u64) -> Option<u64> {
        self.read().unwrap().get(&key).copied()
    }

    fn insert(&self, key: u64, value: u64) {
        self.write().unwrap().insert(key, value);
    }

    fn remove(&self, key: u64) {
        self.write().unwrap().remove(&key);
    }

    fn sum(&self) -> u64 {
        self.read().unwrap().values().sum()
    }
}

/// Benchmarks `routine` on a map for each size, passing the map, the keys
/// `0..size` in random order and the iteration count.
fn for_each_size<M: ConcurrentMap>(
    group: &mut Group<'_>,
    routine: impl Fn(&M, &[u64], u64) -> std::time::Duration,
) {
    for size in SIZES {
        let map = M::default();
        let keys = shuffled(0..size);
        group.throughput(Throughput::Elements(size));
        group.bench_function(BenchmarkId::new(M::NAME, size), |b| {
            b.iter_custom(|iters| routine(&map, &keys, iters))
        });
    }
}

fn insert<M: ConcurrentMap>(group: &mut Group<'_>) {
    for_each_size::<M>(group, |map, keys, iters| {
        time_after_setup(iters, || map.remove_all(keys), |()| map.insert_all(keys))
    });
}

fn overwrite<M: ConcurrentMap>(group: &mut Group<'_>) {
    for_each_size::<M>(group, |map, keys, iters| {
        map.insert_all(keys);
        time_after_setup(iters, || (), |()| map.insert_all(keys))
    });
}

fn get_hit<M: ConcurrentMap>(group: &mut Group<'_>) {
    for_each_size::<M>(group, |map, keys, iters| {
        map.insert_all(keys);
        time_after_setup(
            iters,
            || (),
            |()| {
                for &key in keys {
                    black_box(map.get(key).unwrap());
                }
            },
        )
    });
}

fn get_miss<M: ConcurrentMap>(group: &mut Group<'_>) {
    for_each_size::<M>(group, |map, keys, iters| {
        map.insert_all(keys);
        let absent = keys.len() as u64;
        time_after_setup(
            iters,
            || (),
            |()| {
                for &key in keys {
                    assert!(black_box(map.get(key + absent)).is_none());
                }
            },
        )
    });
}

fn remove<M: ConcurrentMap>(group: &mut Group<'_>) {
    for_each_size::<M>(group, |map, keys, iters| {
        time_after_setup(iters, || map.insert_all(keys), |()| map.remove_all(keys))
    });
}

fn iterate<M: ConcurrentMap>(group: &mut Group<'_>) {
    for_each_size::<M>(group, |map, keys, iters| {
        map.insert_all(keys);
        time_after_setup(
            iters,
            || (),
            |()| {
                black_box(map.sum());
            },
        )
    });
}

/// Puts removed entries back without allocating, which only this crate offers.
fn reinsert(group: &mut Group<'_>) {
    for_each_size::<LockFreedom>(group, |map, keys, iters| {
        map.insert_all(keys);
        time_after_setup(
            iters,
            || {
                keys.iter()
                    .map(|key| Map::remove(map, key).unwrap())
                    .collect::<Vec<Removed<u64, u64>>>()
            },
            |removed| {
                for entry in removed {
                    assert!(map.reinsert(entry).created());
                }
            },
        )
    });
}

/// Each thread picks random keys out of `keys`. `READS` percent of operations
/// are reads; the rest are split evenly between inserts and removes, which
/// keeps the map about half full.
fn contended<M: ConcurrentMap, const KEYS: u64, const READS: u64>(group: &mut Group<'_>) {
    for threads in thread_counts() {
        let initial = shuffled(0..KEYS / 2);
        group.throughput(Throughput::Elements(threads as u64 * OPS));
        group.bench_function(BenchmarkId::new(M::NAME, threads), |b| {
            b.iter_custom(|iters| {
                let map = M::default();
                map.insert_all(&initial);
                run_threads(threads, |index| {
                    let mut rng = XorShift::new(index as u64);
                    for _ in 0..iters * OPS {
                        let random = rng.next();
                        let key = random % KEYS;
                        let choice = (random >> 32) % 200;
                        if choice < READS * 2 {
                            black_box(map.get(key));
                        } else if choice % 2 == 0 {
                            map.insert(key, random);
                        } else {
                            map.remove(key);
                        }
                    }
                })
            })
        });
    }
}

fn read_only<M: ConcurrentMap>(group: &mut Group<'_>) {
    contended::<M, SHARED_KEYS, 100>(group);
}

fn read_90<M: ConcurrentMap>(group: &mut Group<'_>) {
    contended::<M, SHARED_KEYS, 90>(group);
}

fn read_50<M: ConcurrentMap>(group: &mut Group<'_>) {
    contended::<M, SHARED_KEYS, 50>(group);
}

fn read_50_hot<M: ConcurrentMap>(group: &mut Group<'_>) {
    contended::<M, HOT_KEYS, 50>(group);
}

fn bench(c: &mut Criterion) {
    compare!(c, "map/insert", insert, [LockFreedom, Dash, Locked]);
    compare!(c, "map/overwrite", overwrite, [LockFreedom, Dash, Locked]);
    compare!(c, "map/get_hit", get_hit, [LockFreedom, Dash, Locked]);
    compare!(c, "map/get_miss", get_miss, [LockFreedom, Dash, Locked]);
    compare!(c, "map/remove", remove, [LockFreedom, Dash, Locked]);
    compare!(c, "map/iterate", iterate, [LockFreedom, Dash, Locked]);

    let mut group = c.benchmark_group("map/reinsert");
    common::configure(&mut group);
    reinsert(&mut group);
    group.finish();

    compare!(
        c,
        "map/contended_read_100",
        read_only,
        [LockFreedom, Dash, Locked]
    );
    compare!(
        c,
        "map/contended_read_90",
        read_90,
        [LockFreedom, Dash, Locked]
    );
    compare!(
        c,
        "map/contended_read_50",
        read_50,
        [LockFreedom, Dash, Locked]
    );
    compare!(
        c,
        "map/contended_read_50_hot",
        read_50_hot,
        [LockFreedom, Dash, Locked]
    );
}

criterion_group!(benches, bench);
criterion_main!(benches);
