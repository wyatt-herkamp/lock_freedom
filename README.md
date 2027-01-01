# lock_freedom

[![Latest version](https://img.shields.io/crates/v/lock_freedom)](https://crates.io/crates/lock_freedom)
[![docs.rs](https://docs.rs/lock_freedom/badge.svg)][release-docs]
[![Rust CI](https://github.com/wyatt-herkamp/lock_freedom/actions/workflows/rust.yml/badge.svg?branch=master)](https://github.com/wyatt-herkamp/lock_freedom/actions/workflows/rust.yml)
[![Docs build](https://github.com/wyatt-herkamp/lock_freedom/actions/workflows/docs.yml/badge.svg?branch=master)][master-docs]

`lock_freedom` provides lock-free collections, FIFO channels, and per-object
thread-local storage for Rust. It is a fork of [lockfree](https://gitlab.com/bzim/lockfree/).

## Getting started

Add the published crate to your project with Cargo.

```sh
cargo add lock_freedom
```

A `Queue` returns items in insertion order. Calling `pop` on an empty queue
returns `None` immediately.

```rust
use lock_freedom::prelude::Queue;

fn main() {
    let queue = Queue::new();
    queue.push("first");
    queue.push("second");

    assert_eq!(queue.pop(), Some("first"));
    assert_eq!(queue.pop(), Some("second"));
    assert_eq!(queue.pop(), None);
}
```

See the [released API documentation][release-docs] for the crates.io version.
The [development documentation][master-docs] tracks `master`, which requires
Rust 1.85 or later.

## Available APIs

On `master`, the default `std` feature enables the full API.

| API | Requires `std` |
| --- | --- |
| Collections (`Map`, `Set`, `Queue`, `Stack`) | Yes |
| Single-consumer channels (`spsc`, `mpsc`) | No |
| Multi-consumer channels (`spmc`, `mpmc`) | Yes |
| Per-object thread-local storage (`ThreadLocal`) | Yes |
| Deferred memory reclamation (`incin::Incinerator`) | Yes |
| Shared removable values (`removable::Removable`) | No |
| Allocation utilities (`owned_alloc`) | No |

### Choosing a channel

Choose a channel by the number of producers and consumers that share it.

| Producers | Single consumer | Multiple consumers |
| --- | --- | --- |
| Single | `spsc` | `spmc` |
| Multiple | `mpsc` | `mpmc` |

`recv()` never waits for a message. When the channel is empty, it returns
`Err(RecvErr::NoMessage)` if a sender is still connected or
`Err(RecvErr::NoSender)` if all senders have disconnected.

## Using the crate without `std`

The public `owned_alloc` module and `no_std` support for SPSC and MPSC channels
are available on `master` and are absent from release `0.1.1`. To use them,
disable default features in your project's `Cargo.toml` and depend on `master`.

```toml
[dependencies]
lock_freedom = { git = "https://github.com/wyatt-herkamp/lock_freedom", branch = "master", default-features = false }
```

The channels require a global allocator and a target with pointer-width atomics.
To build and test the crate locally without default features, run

```sh
cargo build --no-default-features
cargo test --no-default-features
```

## Project resources

- [Changelog](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md)
- [Benchmarks](BENCHMARKS.md)
- [MIT license](LICENSE)
- [C11 implementation of the incinerator](https://gitlab.com/bzim/c11-incinerator/)

[release-docs]: https://docs.rs/lock_freedom/latest/lock_freedom/
[master-docs]: https://wyatt-herkamp.github.io/lock_freedom/lock_freedom/
