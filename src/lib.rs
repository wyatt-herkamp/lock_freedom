#![cfg_attr(not(feature = "std"), no_std)]
#![warn(missing_docs)]
//! A crate providing lock-free data structures and a solution for the "ABA
//! problem" related to pointers.
//!
//! The incinerator is the API which tries to solve the "ABA problem" when
//! related to pointer dropping. With incinerator, every thread has a local
//! garbage list. Dropping a shared object consist of first removing the pointer
//! from the shared context, then adding the pointer to the garbage list.
//! A "pause counter" is checked. If the counter is zero, then the whole list
//! is deleted, otherwise, the list will only be deleted later.
//!
//! This counter is counting how many times the incinerator was asked to
//! "pause". A thread may pause the incinerator to load and use the shared
//! pointer, and this is why it is important to remove the pointer from the
//! shared context before deleting. Previous version of lockfree used a global
//! incinerator. Currently, a per-object incinerator is used.
//!
//! # Features
//!
//! Disable the default `std` feature to use [`removable::Removable`], the
//! [`owned_alloc`] types and the [`channel::spsc`] and [`channel::mpsc`]
//! channels in a `no_std` crate. The channels require an allocator and
//! pointer-width atomic operations.
//!
//! ```
//! use lock_freedom::prelude::{mpsc, spsc};
//!
//! let (mut tx, mut rx) = spsc::create();
//! tx.send(42).unwrap();
//! let (output, mut input) = mpsc::create();
//! output.send(rx.recv().unwrap()).unwrap();
//! assert_eq!(input.recv(), Ok(42));
//! ```
//!
#![cfg_attr(
    feature = "std",
    doc = "The default `std` feature also provides
[`tls::ThreadLocal`], [`map::Map`], [`set::Set`], [`stack::Stack`], [`queue::Queue`]
and the multi-consumer channels [`channel::spmc`] and [`channel::mpmc`].
A deque is planned."
)]
//!
//! # Performance Guide
//! In order to achieve a better time performance with lockfree, it is
//! recommended to avoid global locking stuff like heap allocation.

extern crate alloc;
#[cfg(all(test, not(feature = "std")))]
extern crate std;

pub mod owned_alloc;
/// Provides convenient re-exports.
pub mod prelude;
/// Incinerator API. The purpouse of this module is to solve the "ABA problem"
/// related to pointers while still being lock-free. See documentation of the
/// inner type for more details.
#[macro_use]
#[cfg(feature = "std")]
pub mod incin;

/// A wait-free per-object Thread Local Storage (TLS).
#[cfg(feature = "std")]
pub mod tls;

/// A lock-free queue.
#[cfg(feature = "std")]
pub mod queue;

/// A lock-free stack.
#[cfg(feature = "std")]
pub mod stack;

/// A lock-free map.
#[cfg(feature = "std")]
pub mod map;

/// A lock-free set.
#[cfg(feature = "std")]
pub mod set;

/// Collection of lock-free FIFO channels. These channels are fully asynchronous
/// and their receivers do not provide any sort of `wait-for-message` operation.
/// It would be blocking otherwise, thus not lock-free. If you need such a
/// mechanism, consider using this channel with a `Condvar` or `thread::park`.
///
/// Without the `std` feature, only SPSC and MPSC channels are available.
pub mod channel;

/// A shared removable value. No extra allocation is necessary.
pub mod removable;

#[allow(dead_code)]
mod ptr;

/// Auto-trait bounds that must keep rejecting these types.
///
/// ```compile_fail
/// fn assert_sync<T: Sync>() {}
/// assert_sync::<lock_freedom::tls::ThreadLocal<std::rc::Rc<()>>>();
/// ```
///
/// ```compile_fail
/// fn assert_send<T: Send>() {}
/// assert_send::<lock_freedom::tls::ThreadLocal<std::rc::Rc<()>>>();
/// ```
///
/// ```compile_fail
/// fn assert_sync<T: Sync>() {}
/// assert_sync::<lock_freedom::map::Map<u8, std::sync::MutexGuard<'static, u8>>>();
/// ```
///
/// ```compile_fail
/// fn assert_send<T: Send>() {}
/// assert_send::<lock_freedom::map::ReadGuard<'static, u8, std::cell::Cell<u8>>>();
/// ```
///
/// The same assertions compile for types that satisfy the bounds:
///
/// ```
/// fn assert_send_sync<T: Send + Sync>() {}
/// assert_send_sync::<lock_freedom::tls::ThreadLocal<std::cell::Cell<u8>>>();
/// assert_send_sync::<lock_freedom::map::Map<u8, u8>>();
/// assert_send_sync::<lock_freedom::map::ReadGuard<'static, u8, u8>>();
/// assert_send_sync::<lock_freedom::set::Set<u8>>();
/// assert_send_sync::<lock_freedom::queue::Queue<std::cell::Cell<u8>>>();
/// assert_send_sync::<lock_freedom::stack::Stack<std::cell::Cell<u8>>>();
/// ```
#[cfg(all(doctest, feature = "std"))]
struct _AutoTraitBounds;
