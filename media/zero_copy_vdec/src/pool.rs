/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::{bounded, Receiver, RecvTimeoutError, Sender};
use parking_lot::Mutex;

pub trait SlotBusyCheck: Send + Sync + 'static {
    fn is_busy(&self, slot_index: usize) -> bool;
}

pub struct AlwaysReadyCheck;

impl SlotBusyCheck for AlwaysReadyCheck {
    fn is_busy(&self, _slot_index: usize) -> bool {
        false
    }
}

struct PoolInner {
    slot_count: usize,
    release_tx: Sender<usize>,
    release_rx: Receiver<usize>,
    busy_check: Arc<dyn SlotBusyCheck>,
    closed: AtomicBool,
}

pub struct SlotLease {
    slot_index: usize,
    inner: Arc<PoolInner>,
}

impl SlotLease {
    pub fn slot_index(&self) -> usize {
        self.slot_index
    }
}

impl Drop for SlotLease {
    fn drop(&mut self) {
        if !self.inner.closed.load(Ordering::Acquire) {
            let _ = self.inner.release_tx.try_send(self.slot_index);
        }
    }
}

pub struct SurfacePool {
    inner: Arc<PoolInner>,
    acquire_lock: Mutex<()>,
}

impl SurfacePool {
    pub fn new(slot_count: usize, busy_check: Arc<dyn SlotBusyCheck>) -> Self {
        let cap = slot_count.max(1);
        let (tx, rx) = bounded(cap);
        for i in 0..slot_count {
            let _ = tx.send(i);
        }
        Self {
            inner: Arc::new(PoolInner {
                slot_count,
                release_tx: tx,
                release_rx: rx,
                busy_check,
                closed: AtomicBool::new(false),
            }),
            acquire_lock: Mutex::new(()),
        }
    }

    pub fn len(&self) -> usize {
        self.inner.slot_count
    }

    pub fn acquire(&self, timeout: Duration) -> Option<SlotLease> {
        let _guard = self.acquire_lock.lock();
        if self.inner.closed.load(Ordering::Acquire) || self.inner.slot_count == 0 {
            return None;
        }

        let deadline = Instant::now() + timeout;
        let mut busy_deferred: Vec<usize> = Vec::new();

        loop {
            let now = Instant::now();
            if now >= deadline {
                for idx in busy_deferred {
                    let _ = self.inner.release_tx.try_send(idx);
                }
                return None;
            }
            let remaining = deadline.saturating_duration_since(now);
            let wait = remaining.min(Duration::from_micros(250));

            match self.inner.release_rx.recv_timeout(wait) {
                Ok(idx) => {
                    if self.inner.closed.load(Ordering::Acquire) {
                        return None;
                    }
                    if !self.inner.busy_check.is_busy(idx) {
                        for deferred in busy_deferred {
                            let _ = self.inner.release_tx.try_send(deferred);
                        }
                        return Some(SlotLease {
                            slot_index: idx,
                            inner: Arc::clone(&self.inner),
                        });
                    }
                    busy_deferred.push(idx);
                    if self.inner.release_rx.is_empty() && !busy_deferred.is_empty() {
                        // Brief low-jitter spin/yield check before sleeping so 8K60 DPB
                        // fences never stall on coarse OS timer ticks (up to 15.6ms on Windows).
                        for _ in 0..8 {
                            std::hint::spin_loop();
                        }
                        let mut found = None;
                        let mut still_busy = Vec::with_capacity(busy_deferred.len());
                        for deferred in busy_deferred.drain(..) {
                            if found.is_none() && !self.inner.busy_check.is_busy(deferred) {
                                found = Some(deferred);
                            } else {
                                still_busy.push(deferred);
                            }
                        }
                        if let Some(ready_idx) = found {
                            for idx in still_busy {
                                let _ = self.inner.release_tx.try_send(idx);
                            }
                            return Some(SlotLease {
                                slot_index: ready_idx,
                                inner: Arc::clone(&self.inner),
                            });
                        }
                        busy_deferred = still_busy;
                        std::thread::yield_now();
                        std::thread::sleep(Duration::from_micros(200).min(remaining));
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    if self.inner.closed.load(Ordering::Acquire) {
                        return None;
                    }
                    let mut found = None;
                    let mut still_busy = Vec::with_capacity(busy_deferred.len());
                    for deferred in busy_deferred.drain(..) {
                        if found.is_none() && !self.inner.busy_check.is_busy(deferred) {
                            found = Some(deferred);
                        } else {
                            still_busy.push(deferred);
                        }
                    }
                    if let Some(ready_idx) = found {
                        for idx in still_busy {
                            let _ = self.inner.release_tx.try_send(idx);
                        }
                        return Some(SlotLease {
                            slot_index: ready_idx,
                            inner: Arc::clone(&self.inner),
                        });
                    }
                    busy_deferred = still_busy;
                }
                Err(RecvTimeoutError::Disconnected) => return None,
            }
        }
    }

    pub fn close(&self) {
        self.inner.closed.store(true, Ordering::Release);
    }
}

impl Drop for SurfacePool {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    struct BusyThreshold {
        busy_slot: usize,
        remaining_checks: AtomicUsize,
    }

    impl SlotBusyCheck for BusyThreshold {
        fn is_busy(&self, slot_index: usize) -> bool {
            if slot_index != self.busy_slot {
                return false;
            }
            let prev = self.remaining_checks.load(Ordering::Acquire);
            if prev > 0 {
                self.remaining_checks.fetch_sub(1, Ordering::AcqRel);
                true
            } else {
                false
            }
        }
    }

    #[test]
    fn test_pool_acquire_recycle_and_busy_defer() {
        let check = Arc::new(BusyThreshold {
            busy_slot: 0,
            remaining_checks: AtomicUsize::new(1),
        });
        let pool = SurfacePool::new(2, check);
        assert_eq!(pool.len(), 2);

        let a = pool.acquire(Duration::from_millis(50)).unwrap();
        assert_eq!(a.slot_index(), 1);
        let b = pool.acquire(Duration::from_millis(50)).unwrap();
        assert_eq!(b.slot_index(), 0);
        assert!(pool.acquire(Duration::from_millis(5)).is_none());

        drop(a);
        let c = pool.acquire(Duration::from_millis(50)).unwrap();
        assert_eq!(c.slot_index(), 1);
        pool.close();
        assert!(pool.acquire(Duration::from_millis(50)).is_none());
    }
}
