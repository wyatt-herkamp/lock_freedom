mod common;

use std::{collections::VecDeque, sync::Mutex};

use common::{
    bag::{self, Bag},
    compare,
};
use criterion::{Criterion, criterion_group, criterion_main};
use crossbeam_queue::SegQueue;
use lock_freedom::queue::Queue;

impl Bag for Queue<u64> {
    const NAME: &'static str = "lock_freedom";

    fn push(&self, value: u64) {
        Queue::push(self, value);
    }

    fn pop(&self) -> Option<u64> {
        Queue::pop(self)
    }
}

impl Bag for SegQueue<u64> {
    const NAME: &'static str = "crossbeam";

    fn push(&self, value: u64) {
        SegQueue::push(self, value);
    }

    fn pop(&self) -> Option<u64> {
        SegQueue::pop(self)
    }
}

impl Bag for Mutex<VecDeque<u64>> {
    const NAME: &'static str = "mutex";

    fn push(&self, value: u64) {
        self.lock().unwrap().push_back(value);
    }

    fn pop(&self) -> Option<u64> {
        self.lock().unwrap().pop_front()
    }
}

fn bench(c: &mut Criterion) {
    compare!(c, "queue/push", bag::push, [Queue<u64>, SegQueue<u64>, Mutex<VecDeque<u64>>]);
    compare!(c, "queue/pop", bag::pop, [Queue<u64>, SegQueue<u64>, Mutex<VecDeque<u64>>]);
    compare!(c, "queue/push_pop", bag::push_pop, [Queue<u64>, SegQueue<u64>, Mutex<VecDeque<u64>>]);
    compare!(c, "queue/contended_push_pop", bag::contended_push_pop, [Queue<u64>, SegQueue<u64>, Mutex<VecDeque<u64>>]);
    compare!(c, "queue/producer_consumer", bag::producer_consumer, [Queue<u64>, SegQueue<u64>, Mutex<VecDeque<u64>>]);
}

criterion_group!(benches, bench);
criterion_main!(benches);
