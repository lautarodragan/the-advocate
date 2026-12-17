//! What the program tells the allocator.

/// Has every allocation of a mebibyte or more mapped on its own, so it goes
/// back to the system the moment it is freed.
///
/// glibc starts mapping them from 128 KiB, but raises that each time one is
/// freed, up to 32 MiB, and from then on takes them from a heap per thread
/// that only shrinks from its end. A build converts maps on every core, each
/// with pictures of tens of megabytes that live for seconds, and what a
/// thread freed stayed with it until the end: with Vampires Dawn, a
/// gibibyte at the peak (2026-12-17). Saying the threshold fixes it. Mapping again costs
/// the kernel zeroing the pages, which is why it is not lower: what is asked
/// for constantly is far smaller than this.
///
/// Only an advice, and only to glibc: nothing depends on it being taken, and
/// with another allocator there is nothing to say.
pub fn give_back_what_is_big() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // From glibc's `malloc.h`. Declared here and not taken from the
        // `libc` crate, which is all `advocate` would want of it.
        const M_MMAP_THRESHOLD: std::ffi::c_int = -3;
        extern "C" {
            fn mallopt(param: std::ffi::c_int, value: std::ffi::c_int) -> std::ffi::c_int;
        }
        // SAFETY: it takes two integers and only sets the allocator's own
        // state; `main` calls it before there is another thread.
        unsafe {
            mallopt(M_MMAP_THRESHOLD, 1 << 20);
        }
    }
}
