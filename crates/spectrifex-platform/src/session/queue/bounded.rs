//! A short queue of things ready to use, with a bound and a flush.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};

use super::{Bell, lock, wait};

struct Items<T> {
    queue: VecDeque<T>,
    closed: bool,
    flushes: u64,
}

/// A short queue of things ready to use: the decoded frames.
pub struct BoundedQueue<T> {
    inner: Mutex<Items<T>>,
    space: Condvar,
    capacity: usize,
    bell: Bell,
}

impl<T> BoundedQueue<T> {
    pub fn new(capacity: usize, bell: Bell) -> Self {
        Self {
            inner: Mutex::new(Items {
                queue: VecDeque::new(),
                closed: false,
                flushes: 0,
            }),
            space: Condvar::new(),
            capacity,
            bell,
        }
    }

    /// Adds, waiting for room. `false`, with the item dropped, when the queue
    /// is closed or flushed while waiting.
    pub fn push(&self, item: T) -> bool {
        // MUT: changed under its lock.
        let mut inner = lock(&self.inner);
        let seen = inner.flushes;
        while inner.queue.len() >= self.capacity && !inner.closed && inner.flushes == seen {
            inner = wait(&self.space, inner);
        }
        if inner.closed || inner.flushes != seen {
            return false;
        }
        inner.queue.push_back(item);
        drop(inner);
        (self.bell)();
        true
    }

    pub fn pop(&self) -> Option<T> {
        let item = lock(&self.inner).queue.pop_front();
        if item.is_some() {
            self.space.notify_all();
        }
        item
    }

    /// Reads the first item without taking it.
    pub fn peek<R>(&self, read: impl FnOnce(&T) -> R) -> Option<R> {
        lock(&self.inner).queue.front().map(read)
    }

    /// Drops what is queued and lets a waiting producer give up.
    pub fn flush(&self) {
        // MUT: changed under its lock.
        let mut inner = lock(&self.inner);
        inner.queue.clear();
        inner.flushes += 1;
        drop(inner);
        self.space.notify_all();
        (self.bell)();
    }

    pub fn close(&self) {
        // MUT: changed under its lock.
        let mut inner = lock(&self.inner);
        inner.closed = true;
        inner.queue.clear();
        drop(inner);
        self.space.notify_all();
    }
}
