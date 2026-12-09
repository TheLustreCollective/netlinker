use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

const SLACK: usize = 4096;

static PEAK: AtomicUsize = AtomicUsize::new(0);

struct Peak;

#[global_allocator]
static ALLOCATOR: Peak = Peak;

unsafe impl GlobalAlloc for Peak {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        PEAK.fetch_max(layout.size(), Relaxed);

        // SAFETY: the caller keeps the contract of `GlobalAlloc`, and System takes it as is.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        PEAK.fetch_max(layout.size(), Relaxed);

        // SAFETY: the caller keeps the contract of `GlobalAlloc`, and System takes it as is.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        PEAK.fetch_max(size, Relaxed);

        // SAFETY: the caller keeps the contract of `GlobalAlloc`, and System takes it as is.
        unsafe { System.realloc(at, layout, size) }
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        // SAFETY: the caller keeps the contract of `GlobalAlloc`, and System takes it as is.
        unsafe { System.dealloc(at, layout) }
    }
}

/// Runs `f` and panics when one allocation in it was larger than `factor`
/// times `input` bytes, with a small constant on top: a length field of the
/// input must not size a buffer.
pub fn bounded<T>(input: usize, factor: usize, f: impl FnOnce() -> T) -> T {
    PEAK.store(0, Relaxed);

    let x = f();
    let peak = PEAK.load(Relaxed);
    let limit = factor * input + SLACK;

    assert!(
        peak <= limit,
        "one allocation of {peak} bytes for {input} input bytes (limit {limit})"
    );

    x
}
