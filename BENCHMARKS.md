# Benchmarks

The benchmarks live in [`benches`](benches) and use
[Criterion](https://docs.rs/criterion). They cover single-threaded cost and
behavior under contention, next to standard library and ecosystem alternatives.

| Target       | Measures                                        | Compared with                                           |
| ------------ | ----------------------------------------------- | ------------------------------------------------------- |
| `map`        | `Map`                                           | `dashmap::DashMap`, `RwLock<HashMap>`                   |
| `set`        | `Set`                                           | `dashmap::DashSet`, `RwLock<HashSet>`                   |
| `queue`      | `Queue`                                         | `crossbeam_queue::SegQueue`, `Mutex<VecDeque>`          |
| `stack`      | `Stack`                                         | `Mutex<Vec>`                                            |
| `channel`    | SPSC, MPSC, SPMC and MPMC channels              | `crossbeam_channel::unbounded`, `std::sync::mpsc`       |
| `tls`        | `ThreadLocal`, with and without a cached ID     | `std::thread_local!`, `Mutex<HashMap<ThreadId, _>>`     |
| `incin`      | Pausing and adding garbage to the `Incinerator` | nothing, it is the overhead behind the other structures |
| `primitives` | `Removable` and `OwnedAlloc`                    | `Mutex<Option>`, `Box`                                  |

## Running

```sh
# Everything (about 20 minutes on 32 threads)
cargo bench

# One target
cargo bench --bench queue

# Only the IDs matching a regex
cargo bench --bench map -- 'contended.*/lock_freedom'

# Run each benchmark once, without measuring, to check that it works
cargo bench -- --test
```

IDs look like `<structure>/<workload>/<implementation>/<parameter>`. The
parameter is the number of entries, the number of threads, or the number of
producers and consumers (`3p1c`). Thread counts are powers of two up to 32,
limited by the available parallelism.

Plots are written to `target/criterion/report/index.html`.

## Comparing changes

```sh
git switch master
cargo bench --bench queue -- --save-baseline master
git switch my-branch
cargo bench --bench queue -- --baseline master
```

## Reading the results

- Contended benchmarks report the time from the first thread starting to the
  last one finishing. Throughput counts the operations of all threads together,
  so perfect scaling doubles it when the threads double.
- In `contended_read_N`, `N` percent of operations are reads and the rest are
  inserts and removes. The `hot` variant uses only 16 keys.
- Single-threaded benchmarks reuse one structure, so its internal tables are
  already allocated when timing starts. Contended ones create a structure for
  each sample.
- Under contention, garbage is only freed when no thread is inside an operation.
  It piles up during a sample, so expect memory peaks above 1 GB.
- Maps and sets use an unseeded hasher so that runs are comparable.

Results only compare within one machine. For stable numbers, close other
programs, use the `performance` CPU governor, and expect more noise once the
threads exceed the physical cores.
