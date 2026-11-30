//! Which instruction sets this machine has, detected once.
//!
//! Detection is a one-time `is_x86_feature_detected!` per feature; the result is
//! cached so the kernels do not pay for it per call.

/// Instruction sets the kernels can use.
#[derive(Clone, Copy, Debug)]
pub struct Features {
    /// AVX2 and FMA together: the fused multiply-add is what the kernel needs,
    /// and every AVX2 CPU has it in practice, but both are tested.
    pub avx2_fma: bool,
}

static FEATURES: std::sync::OnceLock<Features> = std::sync::OnceLock::new();

/// Number of workers requested before the pool was created; 0 means "decide".
static REQUESTED_THREADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

static POOL: std::sync::OnceLock<crate::parallel::Pool> = std::sync::OnceLock::new();

/// Largest worker count used by default.
///
/// The stacks are 182 rows of 192 channels: past a handful of workers each part
/// is a few rows, the rendezvous costs more than the work it splits, and on a
/// hybrid CPU some parts land on the slow cores and hold up the barrier.
/// Measured on a 24-core i9-13900K, `hello` at 25 runs: 4 workers 24.4 ms,
/// 6 workers 22.0 ms, 8 workers 26.2 ms, 16 workers 33.8 ms.
const DEFAULT_MAX_THREADS: usize = 6;

/// Ask for a worker count; 0 means "choose one". Has no effect once the pool
/// exists, which happens at the first parallel kernel call.
pub fn set_threads(count: usize) {
    REQUESTED_THREADS.store(count, std::sync::atomic::Ordering::SeqCst);
}

/// Number of workers in the pool.
pub fn threads() -> usize {
    pool().threads()
}

/// The shared worker pool, created on first use.
pub fn pool() -> &'static crate::parallel::Pool {
    POOL.get_or_init(|| {
        let requested = REQUESTED_THREADS.load(std::sync::atomic::Ordering::SeqCst);
        let count = if requested > 0 {
            requested
        } else {
            std::thread::available_parallelism()
                .map(|count| count.get())
                .unwrap_or(1)
                .saturating_sub(1)
                .min(DEFAULT_MAX_THREADS)
        };
        crate::parallel::Pool::new(count)
    })
}

/// The features available on this machine.
///
/// Build with `--features force-scalar` to disable the vector kernels, which is
/// how the scalar baseline is measured end to end.
pub fn features() -> &'static Features {
    FEATURES.get_or_init(|| {
        #[cfg(all(
            any(target_arch = "x86", target_arch = "x86_64"),
            not(feature = "force-scalar")
        ))]
        {
            Features {
                avx2_fma: std::arch::is_x86_feature_detected!("avx2")
                    && std::arch::is_x86_feature_detected!("fma"),
            }
        }
        #[cfg(not(all(
            any(target_arch = "x86", target_arch = "x86_64"),
            not(feature = "force-scalar")
        )))]
        {
            Features { avx2_fma: false }
        }
    })
}
