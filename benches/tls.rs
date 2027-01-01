mod common;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    hint::black_box,
    sync::Mutex,
    thread::{self, ThreadId as StdThreadId},
};

use common::{Group, OPS, compare, run_threads, thread_counts, time_after_setup};
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use lock_freedom::tls::{ThreadId, ThreadLocal};

/// Storage with one counter per thread.
trait Storage: Default + Sync {
    const NAME: &'static str;

    /// Whatever a thread can cache between accesses.
    type Token: Copy;

    fn token() -> Self::Token;

    /// Initializes the entry of the current thread.
    fn init(&self);
    fn increment(&self, token: Self::Token);
}

#[derive(Default)]
struct Uncached(ThreadLocal<Cell<u64>>);

impl Storage for Uncached {
    const NAME: &'static str = "lock_freedom";
    type Token = ();

    fn token() {}

    fn init(&self) {
        self.0.with_default();
    }

    fn increment(&self, (): ()) {
        let counter = self.0.get().unwrap();
        counter.set(counter.get() + 1);
    }
}

#[derive(Default)]
struct CachedId(ThreadLocal<Cell<u64>>);

impl Storage for CachedId {
    const NAME: &'static str = "lock_freedom_cached_id";
    type Token = ThreadId;

    fn token() -> ThreadId {
        ThreadId::current()
    }

    fn init(&self) {
        self.0.with_default();
    }

    fn increment(&self, id: ThreadId) {
        let counter = self.0.get_with_id(id).unwrap();
        counter.set(counter.get() + 1);
    }
}

thread_local! {
    static COUNTER: Cell<u64> = const { Cell::new(0) };
}

/// A static rather than a per-object storage, so it is a lower bound more than
/// a replacement.
#[derive(Default)]
struct StdThreadLocal;

impl Storage for StdThreadLocal {
    const NAME: &'static str = "std";
    type Token = ();

    fn token() {}

    fn init(&self) {}

    fn increment(&self, (): ()) {
        COUNTER.with(|counter| black_box(counter).set(counter.get() + 1));
    }
}

#[derive(Default)]
struct Locked(Mutex<HashMap<StdThreadId, u64>>);

impl Storage for Locked {
    const NAME: &'static str = "mutex";
    type Token = ();

    fn token() {}

    fn init(&self) {
        self.0.lock().unwrap().insert(thread::current().id(), 0);
    }

    fn increment(&self, (): ()) {
        *self
            .0
            .lock()
            .unwrap()
            .get_mut(&thread::current().id())
            .unwrap() += 1;
    }
}

fn access<S: Storage>(group: &mut Group<'_>) {
    let storage = S::default();
    storage.init();
    let token = S::token();
    group.throughput(Throughput::Elements(1));
    group.bench_function(S::NAME, |b| b.iter(|| black_box(&storage).increment(token)));
}

fn contended_access<S: Storage>(group: &mut Group<'_>) {
    for threads in thread_counts() {
        let storage = S::default();
        group.throughput(Throughput::Elements(threads as u64 * OPS));
        group.bench_function(BenchmarkId::new(S::NAME, threads), |b| {
            b.iter_custom(|iters| {
                run_threads(threads, |_| {
                    storage.init();
                    let token = S::token();
                    for _ in 0..iters * OPS {
                        black_box(&storage).increment(token);
                    }
                })
            })
        });
    }
}

fn first_access(c: &mut Criterion) {
    const STORAGES: u64 = 256;
    let storages: RefCell<Vec<ThreadLocal<u64>>> =
        RefCell::new((0..STORAGES).map(|_| ThreadLocal::new()).collect());

    let mut group = c.benchmark_group("tls/first_access");
    common::configure(&mut group);
    group.throughput(Throughput::Elements(STORAGES));
    group.bench_function("lock_freedom", |b| {
        b.iter_custom(|iters| {
            time_after_setup(
                iters,
                || {
                    storages
                        .borrow_mut()
                        .iter_mut()
                        .for_each(ThreadLocal::clear)
                },
                |()| {
                    for storage in storages.borrow().iter() {
                        black_box(storage.with_init(|| 1_u64));
                    }
                },
            )
        })
    });
    group.finish();
}

fn bench(c: &mut Criterion) {
    compare!(
        c,
        "tls/access",
        access,
        [Uncached, CachedId, StdThreadLocal, Locked]
    );
    first_access(c);
    compare!(
        c,
        "tls/contended_access",
        contended_access,
        [Uncached, CachedId, StdThreadLocal, Locked]
    );
}

criterion_group!(benches, bench);
criterion_main!(benches);
