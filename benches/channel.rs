mod common;

use std::{
    hint::black_box,
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc as std_mpsc,
    },
    thread,
};

use common::{Group, OPS, Worker, run_workers, thread_counts};
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use crossbeam_channel as crossbeam;
use lock_freedom::channel::{RecvErr, mpmc, mpsc, spmc, spsc};

enum Failure {
    Empty,
    Disconnected,
}

trait Sender: Send {
    fn send(&mut self, message: u64);
}

trait Receiver: Send {
    fn try_recv(&mut self) -> Result<u64, Failure>;
}

macro_rules! impl_lock_freedom {
    ($($channel:ident),+) => {$(
        impl Sender for $channel::Sender<u64> {
            fn send(&mut self, message: u64) {
                $channel::Sender::send(self, message).unwrap();
            }
        }

        impl Receiver for $channel::Receiver<u64> {
            fn try_recv(&mut self) -> Result<u64, Failure> {
                self.recv().map_err(|err| match err {
                    RecvErr::NoMessage => Failure::Empty,
                    RecvErr::NoSender => Failure::Disconnected,
                })
            }
        }
    )+};
}
impl_lock_freedom!(spsc, mpsc, spmc, mpmc);

macro_rules! impl_blocking_api {
    ($($channel:ident),+) => {$(
        impl Sender for $channel::Sender<u64> {
            fn send(&mut self, message: u64) {
                $channel::Sender::send(self, message).unwrap();
            }
        }

        impl Receiver for $channel::Receiver<u64> {
            fn try_recv(&mut self) -> Result<u64, Failure> {
                $channel::Receiver::try_recv(self).map_err(|err| match err {
                    $channel::TryRecvError::Empty => Failure::Empty,
                    $channel::TryRecvError::Disconnected => Failure::Disconnected,
                })
            }
        }
    )+};
}
impl_blocking_api!(crossbeam, std_mpsc);

fn send_recv<T: Sender, R: Receiver>(
    group: &mut Group<'_>,
    name: &str,
    (mut sender, mut receiver): (T, R),
) {
    group.throughput(Throughput::Elements(1));
    group.bench_function(name, |b| {
        b.iter(|| {
            sender.send(black_box(1));
            receiver.try_recv().ok().unwrap()
        })
    });
}

fn consume(receiver: &mut impl Receiver) -> u64 {
    let mut received = 0;
    let mut disconnected = false;
    loop {
        match receiver.try_recv() {
            Ok(message) => {
                black_box(message);
                received += 1;
                disconnected = false;
            }
            Err(Failure::Empty) => thread::yield_now(),
            // `spmc` and `mpmc` can report the disconnection while the last
            // messages are still queued, so it has to be seen twice in a row.
            Err(Failure::Disconnected) if disconnected => return received,
            Err(Failure::Disconnected) => disconnected = true,
        }
    }
}

/// Streams messages from all senders to all receivers until the senders
/// disconnect. `create` must return one handle per thread.
fn throughput<T: Sender, R: Receiver>(
    group: &mut Group<'_>,
    name: &str,
    (producers, consumers): (usize, usize),
    create: impl Fn() -> (Vec<T>, Vec<R>),
) {
    group.throughput(Throughput::Elements(producers as u64 * OPS));
    let id = BenchmarkId::new(name, format!("{producers}p{consumers}c"));
    group.bench_function(id, |b| {
        b.iter_custom(|iters| {
            let (senders, receivers) = create();
            assert_eq!((senders.len(), receivers.len()), (producers, consumers));
            let received = AtomicU64::new(0);

            let mut workers: Vec<Worker<'_>> = Vec::new();
            for mut sender in senders {
                workers.push(Box::new(move || {
                    for i in 0..iters * OPS {
                        sender.send(i);
                    }
                }));
            }
            for mut receiver in receivers {
                let received = &received;
                workers.push(Box::new(move || {
                    received.fetch_add(consume(&mut receiver), Relaxed);
                }));
            }
            let elapsed = run_workers(workers);

            assert_eq!(received.into_inner(), producers as u64 * iters * OPS);
            elapsed
        })
    });
}

fn handles<T: Clone, R: Clone>(
    (sender, receiver): (T, R),
    (producers, consumers): (usize, usize),
) -> (Vec<T>, Vec<R>) {
    (vec![sender; producers], vec![receiver; consumers])
}

/// For channels whose receiver cannot be cloned.
fn sender_handles<T: Clone, R>((sender, receiver): (T, R), producers: usize) -> (Vec<T>, Vec<R>) {
    (vec![sender; producers], vec![receiver])
}

fn single_threaded(c: &mut Criterion) {
    let mut group = c.benchmark_group("channel/send_recv");
    common::configure(&mut group);
    send_recv(&mut group, "lock_freedom_spsc", spsc::create());
    send_recv(&mut group, "lock_freedom_mpsc", mpsc::create());
    send_recv(&mut group, "lock_freedom_spmc", spmc::create());
    send_recv(&mut group, "lock_freedom_mpmc", mpmc::create());
    send_recv(&mut group, "crossbeam", crossbeam::unbounded());
    send_recv(&mut group, "std", std_mpsc::channel());
    group.finish();
}

fn contended_spsc(c: &mut Criterion) {
    let mut group = c.benchmark_group("channel/spsc");
    common::configure(&mut group);
    let shape = (1, 1);
    throughput(&mut group, "lock_freedom", shape, || {
        let (sender, receiver) = spsc::create();
        (vec![sender], vec![receiver])
    });
    throughput(&mut group, "crossbeam", shape, || {
        handles(crossbeam::unbounded(), shape)
    });
    throughput(&mut group, "std", shape, || {
        sender_handles(std_mpsc::channel(), 1)
    });
    group.finish();
}

fn contended_mpsc(c: &mut Criterion) {
    let mut group = c.benchmark_group("channel/mpsc");
    common::configure(&mut group);
    for producers in thread_counts().filter(|&n| n >= 2).map(|n| n - 1) {
        let shape = (producers, 1);
        throughput(&mut group, "lock_freedom", shape, || {
            sender_handles(mpsc::create(), producers)
        });
        throughput(&mut group, "crossbeam", shape, || {
            handles(crossbeam::unbounded(), shape)
        });
        throughput(&mut group, "std", shape, || {
            sender_handles(std_mpsc::channel(), producers)
        });
    }
    group.finish();
}

fn contended_spmc(c: &mut Criterion) {
    let mut group = c.benchmark_group("channel/spmc");
    common::configure(&mut group);
    for consumers in thread_counts().filter(|&n| n >= 2).map(|n| n - 1) {
        let shape = (1, consumers);
        throughput(&mut group, "lock_freedom", shape, || {
            let (sender, receiver) = spmc::create();
            (vec![sender], vec![receiver; consumers])
        });
        throughput(&mut group, "crossbeam", shape, || {
            handles(crossbeam::unbounded(), shape)
        });
    }
    group.finish();
}

fn contended_mpmc(c: &mut Criterion) {
    let mut group = c.benchmark_group("channel/mpmc");
    common::configure(&mut group);
    for half in thread_counts().filter(|&n| n >= 2).map(|n| n / 2) {
        let shape = (half, half);
        throughput(&mut group, "lock_freedom", shape, || {
            handles(mpmc::create(), shape)
        });
        throughput(&mut group, "crossbeam", shape, || {
            handles(crossbeam::unbounded(), shape)
        });
    }
    group.finish();
}

criterion_group!(
    benches,
    single_threaded,
    contended_spsc,
    contended_mpsc,
    contended_spmc,
    contended_mpmc
);
criterion_main!(benches);
