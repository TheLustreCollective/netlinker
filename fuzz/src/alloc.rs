use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

const SLACK: usize = 4096;

struct Peak {
    max: AtomicUsize,
}

#[global_allocator]
static ALLOCATOR: Peak = Peak {
    max: AtomicUsize::new(0),
};

unsafe impl GlobalAlloc for Peak {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        self.max.fetch_max(layout.size(), Relaxed);

        // SAFETY: the caller keeps the contract of `GlobalAlloc`, and System takes it as is.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        self.max.fetch_max(layout.size(), Relaxed);

        // SAFETY: the caller keeps the contract of `GlobalAlloc`, and System takes it as is.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        self.max.fetch_max(size, Relaxed);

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
    ALLOCATOR.max.store(0, Relaxed);

    let x = f();
    let peak = ALLOCATOR.max.load(Relaxed);
    let limit = factor * input + SLACK;

    assert!(
        peak <= limit,
        "one allocation of {peak} bytes for {input} input bytes (limit {limit})"
    );

    x
}

#[cfg(test)]
mod tests {
    use super::bounded;

    #[test]
    fn bounded_gives_the_value_of_a_small_allocation() {
        assert_eq!(bounded(1 << 21, 1, || vec![7_u8; 8].len()), 8);
    }

    #[test]
    #[should_panic(expected = "one allocation of")]
    fn bounded_panics_on_an_allocation_over_its_limit() {
        bounded(1, 1, || vec![7_u8; 1 << 20].len());
    }
}
