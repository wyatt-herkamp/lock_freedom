mod common;

use std::sync::Mutex;

use common::{
    bag::{self, Bag},
    compare,
};
use criterion::{Criterion, criterion_group, criterion_main};
use lock_freedom::stack::Stack;

impl Bag for Stack<u64> {
    const NAME: &'static str = "lock_freedom";

    fn push(&self, value: u64) {
        Stack::push(self, value);
    }

    fn pop(&self) -> Option<u64> {
        Stack::pop(self)
    }
}

impl Bag for Mutex<Vec<u64>> {
    const NAME: &'static str = "mutex";

    fn push(&self, value: u64) {
        self.lock().unwrap().push(value);
    }

    fn pop(&self) -> Option<u64> {
        self.lock().unwrap().pop()
    }
}

fn bench(c: &mut Criterion) {
    compare!(c, "stack/push", bag::push, [Stack<u64>, Mutex<Vec<u64>>]);
    compare!(c, "stack/pop", bag::pop, [Stack<u64>, Mutex<Vec<u64>>]);
    compare!(c, "stack/push_pop", bag::push_pop, [Stack<u64>, Mutex<Vec<u64>>]);
    compare!(c, "stack/contended_push_pop", bag::contended_push_pop, [Stack<u64>, Mutex<Vec<u64>>]);
    compare!(c, "stack/contended_push", bag::contended_push, [Stack<u64>, Mutex<Vec<u64>>]);
}

criterion_group!(benches, bench);
criterion_main!(benches);
