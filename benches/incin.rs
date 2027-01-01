mod common;

use std::hint::black_box;

use common::{Group, OPS, run_threads, thread_counts};
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use lock_freedom::incin::Incinerator;

const GARBAGE: u64 = 64;

type Incin = Incinerator<Box<u64>>;

fn single_threaded(c: &mut Criterion) {
    let mut group = c.benchmark_group("incin");
    common::configure(&mut group);

    let incin = Incin::new();
    group.throughput(Throughput::Elements(1));
    group.bench_function("pause_resume", |b| {
        b.iter(|| black_box(&incin).pause().resume())
    });
    group.bench_function("add_unpaused", |b| b.iter(|| incin.add(Box::new(1))));

    group.throughput(Throughput::Elements(GARBAGE));
    group.bench_function("add_paused_then_clear", |b| {
        b.iter(|| {
            let pause = incin.pause();
            for i in 0..GARBAGE {
                incin.add(Box::new(i));
            }
            pause.resume();
        })
    });
    group.finish();
}

fn contended(group: &mut Group<'_>, work: impl Fn(&Incin) + Sync) {
    for threads in thread_counts() {
        group.throughput(Throughput::Elements(threads as u64 * OPS));
        group.bench_function(BenchmarkId::new("lock_freedom", threads), |b| {
            b.iter_custom(|iters| {
                let incin = Incin::new();
                run_threads(threads, |_| {
                    for _ in 0..iters * OPS {
                        work(&incin);
                    }
                })
            })
        });
    }
}

fn contended_pause(c: &mut Criterion) {
    let mut group = c.benchmark_group("incin/contended_pause_resume");
    common::configure(&mut group);
    contended(&mut group, |incin| incin.pause().resume());
    group.finish();
}

fn contended_add(c: &mut Criterion) {
    let mut group = c.benchmark_group("incin/contended_pause_add");
    common::configure(&mut group);
    contended(&mut group, |incin| {
        incin.pause_with(|pause| pause.add_to_incin(Box::new(1)));
    });
    group.finish();
}

criterion_group!(benches, single_threaded, contended_pause, contended_add);
criterion_main!(benches);
