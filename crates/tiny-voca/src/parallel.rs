//! A small fork-join thread pool, `std` only.
//!
//! Spawning threads per call would cost more than the work it splits: a
//! transformer block is a few milliseconds and thread creation on Windows is
//! tens of microseconds per thread. The pool is created once and workers park on
//! a condition variable between jobs.
//!
//! # Safety of the job pointer
//!
//! Work items borrow caller data (`&mut [f32]` and friends) that does not live
//! for `'static`. The pointer is therefore type-erased and only used inside a
//! protocol that guarantees the borrow outlives its use: [`Pool::parallel_for`]
//! does not return until every worker has finished the current generation, and
//! workers only touch the pointer while their generation matches the shared one.

use std::sync::{Arc, Condvar, Mutex};

/// One work item: called once per part, from an arbitrary worker.
type Job = dyn Fn(usize) + Sync + 'static;

/// A type-erased job pointer whose lifetime is upheld by the join protocol.
#[derive(Clone, Copy)]
struct JobPointer(*const Job);

// SAFETY: the pointer is only dereferenced by workers that are running the
// generation it was published with, and the publisher does not return until
// they all report completion.
unsafe impl Send for JobPointer {}

struct Shared {
    /// Mirrors `inner.generation`. Workers spin on this before paying for the
    /// mutex, which is what makes a barrier cost microseconds instead of
    /// waiting for the operating system to wake a parked thread.
    epoch: std::sync::atomic::AtomicU64,
    /// Workers that have not yet finished the current job.
    remaining: std::sync::atomic::AtomicUsize,
    inner: Mutex<Inner>,
    work: Condvar,
    done: Condvar,
    /// The first panic a worker caught during the current job. The publisher
    /// re-raises it, so a failed part looks like a failure in the caller rather
    /// than a hang.
    failed: Mutex<Option<Box<dyn std::any::Any + Send>>>,
}

struct Inner {
    generation: u64,
    parts: usize,
    workers: usize,
    job: Option<JobPointer>,
    shutdown: bool,
}

/// Spin iterations before parking. Long enough to cover a barrier, short enough
/// that idle workers give the core back.
const SPIN_ROUNDS: u32 = 4000;

/// A pool of parked workers.
pub struct Pool {
    shared: Arc<Shared>,
    workers: Vec<std::thread::JoinHandle<()>>,
    /// The rendezvous protocol has a single publisher: a second thread calling
    /// `parallel_for` while the first is waiting would overwrite the job.
    publisher: Mutex<()>,
}

impl Pool {
    /// Start `threads` workers.
    pub fn new(threads: usize) -> Pool {
        let shared = Arc::new(Shared {
            epoch: std::sync::atomic::AtomicU64::new(0),
            remaining: std::sync::atomic::AtomicUsize::new(0),
            inner: Mutex::new(Inner {
                generation: 0,
                parts: 0,
                workers: threads,
                job: None,
                shutdown: false,
            }),
            work: Condvar::new(),
            done: Condvar::new(),
            failed: Mutex::new(None),
        });
        let mut workers = Vec::with_capacity(threads);
        for index in 0..threads {
            let shared = Arc::clone(&shared);
            workers.push(
                std::thread::Builder::new()
                    .name(format!("tiny-voca-{index}"))
                    .spawn(move || worker(shared, index))
                    .expect("failed to start a worker thread"),
            );
        }
        Pool {
            shared,
            workers,
            publisher: Mutex::new(()),
        }
    }

    /// Number of workers.
    pub fn threads(&self) -> usize {
        self.workers.len()
    }

    /// Run `body(part)` for every part, on the workers, and return when all of
    /// them have finished.
    ///
    /// Workers with an index past `parts` participate in the rendezvous but do
    /// no work, which keeps the bookkeeping uniform.
    pub fn parallel_for(&self, parts: usize, body: &(dyn Fn(usize) + Sync)) {
        if parts == 0 {
            return;
        }
        if self.workers.is_empty() || parts == 1 {
            for part in 0..parts {
                body(part);
            }
            return;
        }
        // SAFETY: `body` outlives this call, and the call does not return until
        // every worker has finished with the pointer.
        let pointer = JobPointer(unsafe {
            std::mem::transmute::<*const (dyn Fn(usize) + Sync), *const Job>(body as *const _)
        });
        let published = self
            .publisher
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        {
            let mut inner = self.shared.inner.lock().expect("pool mutex poisoned");
            inner.job = Some(pointer);
            inner.parts = parts;
            inner.generation = inner.generation.wrapping_add(1);
            self.shared
                .epoch
                .store(inner.generation, std::sync::atomic::Ordering::Release);
            self.shared
                .remaining
                .store(self.workers.len(), std::sync::atomic::Ordering::Release);
            // Signalled while holding the mutex, so it cannot be lost between a
            // worker's predicate check and its wait.
            self.shared.work.notify_all();
        }
        // Spin for a while: the workers are already awake and will finish a
        // block in tens of microseconds.
        let mut spins = 0;
        while self
            .shared
            .remaining
            .load(std::sync::atomic::Ordering::Acquire)
            > 0
            && spins < SPIN_ROUNDS
        {
            std::hint::spin_loop();
            spins += 1;
        }
        if self
            .shared
            .remaining
            .load(std::sync::atomic::Ordering::Acquire)
            > 0
        {
            let guard = self.shared.inner.lock().expect("pool mutex poisoned");
            let guard = self
                .shared
                .done
                .wait_while(guard, |_| {
                    self.shared
                        .remaining
                        .load(std::sync::atomic::Ordering::Acquire)
                        > 0
                })
                .expect("pool mutex poisoned");
            drop(guard);
        }
        {
            let mut inner = self.shared.inner.lock().expect("pool mutex poisoned");
            inner.job = None;
        }
        // The lock is released before the panic is re-raised: otherwise the
        // next call would find it poisoned by this one.
        drop(published);
        let failed = self
            .shared
            .failed
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(payload) = failed {
            std::panic::resume_unwind(payload);
        }
    }

    /// Split `data` into contiguous chunks, hand each to `body` with its index,
    /// and run the chunks in parallel.
    ///
    /// Chunk order is not the order of delivery: a worker takes whichever chunk
    /// is still unclaimed. The index is the chunk's position in `data`.
    pub fn chunks_mut<T: Send>(
        &self,
        chunk: usize,
        data: &mut [T],
        body: &(dyn Fn(usize, &mut [T]) + Sync),
    ) {
        assert!(chunk > 0, "chunk length must be positive");
        if data.is_empty() {
            return;
        }
        let parts = data.len().div_ceil(chunk);
        let mut queue: Vec<(usize, &mut [T])> = data.chunks_mut(chunk).enumerate().collect();
        if queue.len() == 1 {
            let (index, slice) = queue.pop().expect("one chunk");
            body(index, slice);
            return;
        }
        let queue = Mutex::new(queue);
        self.parallel_for(parts, &|_| {
            let next = queue.lock().expect("chunk mutex poisoned").pop();
            if let Some((index, slice)) = next {
                body(index, slice);
            }
        });
    }

    /// Hand `items` out to the workers, one at a time, and run `body` on each.
    ///
    /// Use this when the work is not one contiguous slice, for example when two
    /// arrays have to be written in step.
    pub fn parallel_items<T: Send>(&self, items: Vec<T>, body: &(dyn Fn(T) + Sync)) {
        if items.is_empty() {
            return;
        }
        let parts = items.len();
        if parts == 1 {
            body(items.into_iter().next().expect("one item"));
            return;
        }
        if self.workers.is_empty() {
            for item in items {
                body(item);
            }
            return;
        }
        let queue = Mutex::new(items);
        self.parallel_for(parts, &|_| {
            let next = queue.lock().expect("item mutex poisoned").pop();
            if let Some(item) = next {
                body(item);
            }
        });
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        {
            let mut inner = self.shared.inner.lock().expect("pool mutex poisoned");
            inner.shutdown = true;
            self.shared.work.notify_all();
        }
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

fn worker(shared: Arc<Shared>, index: usize) {
    use std::sync::atomic::Ordering;
    let mut seen = 0u64;
    loop {
        // Fast path: spin until the epoch moves, so a barrier does not pay for a
        // park/wake cycle.
        let mut spins = 0;
        while shared.epoch.load(Ordering::Relaxed) == seen {
            if spins >= SPIN_ROUNDS {
                let guard = shared.inner.lock().expect("pool mutex poisoned");
                let guard = shared
                    .work
                    .wait_while(guard, |inner| inner.generation == seen && !inner.shutdown)
                    .expect("pool mutex poisoned");
                if guard.shutdown {
                    return;
                }
                drop(guard);
                spins = 0;
            } else {
                std::hint::spin_loop();
                spins += 1;
            }
        }
        let (generation, parts, workers, pointer) = {
            let inner = shared.inner.lock().expect("pool mutex poisoned");
            if inner.shutdown {
                return;
            }
            (inner.generation, inner.parts, inner.workers, inner.job)
        };
        if generation != seen {
            if let Some(pointer) = pointer {
                // SAFETY: the publisher is blocked in `parallel_for` until
                // `remaining` reaches zero, so the borrowed data is still alive,
                // and this worker decrements below before looking for new work.
                let body: &dyn Fn(usize) = unsafe { &*pointer.0 };
                // A panic must still count as "this worker is done": the
                // publisher would otherwise wait for a wake-up that never comes.
                // The payload is handed back so the caller sees the panic.
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut part = index;
                    while part < parts {
                        body(part);
                        part += workers;
                    }
                }));
                if let Err(payload) = outcome {
                    let mut slot = shared.failed.lock().expect("pool mutex poisoned");
                    if slot.is_none() {
                        *slot = Some(payload);
                    }
                }
            }
        }
        seen = generation;
        if shared.remaining.fetch_sub(1, Ordering::AcqRel) == 1 {
            // Take the mutex before signalling so the wake-up cannot slip
            // between the publisher's predicate check and its wait.
            let _guard = shared.inner.lock().expect("pool mutex poisoned");
            shared.done.notify_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn every_part_runs_exactly_once() {
        let pool = Pool::new(4);
        let counts: Vec<AtomicUsize> = (0..64).map(|_| AtomicUsize::new(0)).collect();
        pool.parallel_for(64, &|part| {
            counts[part].fetch_add(1, Ordering::SeqCst);
        });
        assert!(counts.iter().all(|count| count.load(Ordering::SeqCst) == 1));
    }

    #[test]
    fn more_parts_than_workers_are_all_covered() {
        let pool = Pool::new(3);
        let hits = AtomicUsize::new(0);
        pool.parallel_for(50, &|_| {
            hits.fetch_add(1, Ordering::SeqCst);
        });
        assert_eq!(hits.load(Ordering::SeqCst), 50);
    }

    #[test]
    fn chunks_cover_every_element() {
        let pool = Pool::new(4);
        let mut data = vec![0u32; 1000];
        pool.chunks_mut(143, &mut data, &|index, chunk| {
            for (offset, value) in chunk.iter_mut().enumerate() {
                // Chunk order is not delivery order, so the index has to be used
                // to recover the global position.
                *value = (index * 143 + offset) as u32 + 1;
            }
        });
        for (position, value) in data.iter().enumerate() {
            assert!(*value > 0, "element {position} was not touched");
        }
        let unique: std::collections::HashSet<u32> = data.iter().copied().collect();
        assert_eq!(unique.len(), 1000, "two chunks wrote the same position");
    }

    #[test]
    fn repeated_jobs_do_not_leak_state() {
        let pool = Pool::new(3);
        let total = AtomicUsize::new(0);
        for round in 1..=50 {
            pool.parallel_for(5, &|_| {
                total.fetch_add(round, Ordering::SeqCst);
            });
        }
        assert_eq!(total.load(Ordering::SeqCst), 5 * (50 * 51 / 2));
    }

    #[test]
    fn no_workers_means_the_caller_runs_everything() {
        let pool = Pool::new(0);
        let seen = Mutex::new(Vec::new());
        pool.parallel_for(3, &|part| {
            seen.lock().unwrap().push(part);
        });
        assert_eq!(*seen.lock().unwrap(), vec![0, 1, 2]);
    }

    #[test]
    fn a_panicking_part_reaches_the_caller() {
        // A worker that dies without reporting would leave the publisher in
        // `wait_while` for ever; the panic has to come back instead.
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let pool = Pool::new(3);
            let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                pool.parallel_for(8, &|part| {
                    if part == 3 {
                        panic!("part three failed");
                    }
                });
            }));
            // The pool is still usable: every worker reported.
            let total = AtomicUsize::new(0);
            pool.parallel_for(6, &|_| {
                total.fetch_add(1, Ordering::SeqCst);
            });
            send.send((caught.is_err(), total.load(Ordering::SeqCst)))
                .unwrap();
        });
        let got = receive.recv_timeout(std::time::Duration::from_secs(10));
        assert_eq!(
            got,
            Ok((true, 6)),
            "the panic did not come back to the caller"
        );
    }
}
