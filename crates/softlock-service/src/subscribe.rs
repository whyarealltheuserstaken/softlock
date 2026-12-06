//! Bounded per-client-process and service-wide `Subscribe` stream slots.
//!
//! Capping per client PID ensures one App-role process cannot hold every
//! stream slot and starve the owner App's status stream.

use std::collections::HashMap;
use std::sync::Mutex;

/// Maximum concurrent `Subscribe` streams allowed from a single client process.
pub const SUBSCRIBE_PER_PROCESS_CAP: usize = 4;

/// Maximum concurrent `Subscribe` streams allowed across all processes.
pub const SUBSCRIBE_TOTAL_CAP: usize = 32;

#[derive(Default)]
struct Inner {
    total: usize,
    per_pid: HashMap<u32, usize>,
}

/// Tracks active `Subscribe` streams per client PID and service-wide.
pub struct SubscriberSlots {
    per_process_cap: usize,
    total_cap: usize,
    inner: Mutex<Inner>,
}

/// RAII lease for one active `Subscribe` stream. Dropping frees the slot.
pub struct SubscriberSlot<'a> {
    slots: &'a SubscriberSlots,
    pid: u32,
}

impl SubscriberSlots {
    pub fn new(per_process_cap: usize, total_cap: usize) -> Self {
        Self {
            per_process_cap,
            total_cap,
            inner: Mutex::new(Inner::default()),
        }
    }

    pub fn default_caps() -> Self {
        Self::new(SUBSCRIBE_PER_PROCESS_CAP, SUBSCRIBE_TOTAL_CAP)
    }

    /// Acquires a stream slot for `pid`, or returns `None` when either the
    /// per-process cap or the global ceiling is full.
    pub fn acquire(&self, pid: u32) -> Option<SubscriberSlot<'_>> {
        let mut inner = self
            .inner
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let held_by_pid = inner.per_pid.get(&pid).copied().unwrap_or(0);
        if held_by_pid >= self.per_process_cap || inner.total >= self.total_cap {
            return None;
        }
        inner.total += 1;
        *inner.per_pid.entry(pid).or_insert(0) += 1;
        Some(SubscriberSlot { slots: self, pid })
    }

    pub fn active_total(&self) -> usize {
        self.inner
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .total
    }

    pub fn active_for_process(&self, pid: u32) -> usize {
        self.inner
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .per_pid
            .get(&pid)
            .copied()
            .unwrap_or(0)
    }

    fn release(&self, pid: u32) {
        let mut inner = self
            .inner
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        inner.total = inner.total.saturating_sub(1);
        if let Some(count) = inner.per_pid.get_mut(&pid) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                inner.per_pid.remove(&pid);
            }
        }
    }
}

impl Drop for SubscriberSlot<'_> {
    fn drop(&mut self) {
        self.slots.release(self.pid);
    }
}
