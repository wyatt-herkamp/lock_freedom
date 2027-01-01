# lock_freedom [![Latest Version]][crates.io]
[Latest Version]: https://img.shields.io/crates/v/lock_freedom
[crates.io]: https://crates.io/crates/lock_freedom

A fork of the [lockfree](https://gitlab.com/bzim/lockfree/)

[Docs](https://docs.rs/lock_freedom/latest/lock_freedom/)

Lockfree data structures for Rust.

We currently have:
* Per-Object Thread-Local Storage
* Map
* Set
* Queue
* Stack
* SPSC, MPSC, SPMC and MPMC channels

## Using the crate without `std`

Disable the default features to use `removable::Removable` and the SPSC and
MPSC channels without the standard library. The channels need a global
allocator and a target with pointer-width atomics. Multi-consumer channels
and the other collections use thread-local storage and still require `std`.

```sh
cargo build --no-default-features
cargo test --no-default-features
```

# Documentation for the Latest Commit
<https://wyatt-herkamp.github.io/lock_freedom/lock_freedom/>

# Changelog
See [CHANGELOG.md](CHANGELOG.md)

# Contributing
See [CONTRIBUTING.md](CONTRIBUTING.md)

# Benchmarks
See [BENCHMARKS.md](BENCHMARKS.md)

# C11 Incinerator Implementation
<https://gitlab.com/bzim/c11-incinerator/>
