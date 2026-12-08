//! The app's one host of long jobs that start apart from the window that shows them: opening a
//! document, a session's spare script engine. The app makes one [`JobHost`] and hands a clone
//! to whatever starts such a job; the host holds the app's waker, so a job asks the app's
//! window for a frame when it reports and when it ends, and the starter reads its end from the
//! [`HostedJob`] it was given.
//!
//! Until the app gives its waker ([`JobHost::set_waker`]) a job wakes nothing: the starter
//! looks at its job when it next runs.
//!
//! Bound: at most `capacity` jobs run at once, each one thread with one progress counter,
//! one cancel flag and one answer channel, released when its thread ends.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

use super::{JobControl, JobEnd, JobProgress, JobStartError, Waker};

/// A job's thread as [`JobHost::start`] starts it.
#[derive(Clone, Copy, Debug)]
pub struct JobSpec<'a> {
    /// The thread's name.
    pub name: &'a str,
    /// The steps the job reports.
    pub total: usize,
    /// The thread's stack in bytes; `None` for the system's default.
    pub stack: Option<usize>,
}

struct Inner {
    capacity: usize,
    running: AtomicUsize,
    wake: Mutex<Option<Waker>>,
}

impl Inner {
    fn wake(&self) {
        let wake = self
            .wake
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(wake) = wake {
            wake();
        }
    }
}

/// The app's host of long jobs; clones share it.
#[derive(Clone)]
pub struct JobHost {
    inner: Arc<Inner>,
}

impl JobHost {
    /// A host that runs at most `capacity` jobs at once.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        JobHost {
            inner: Arc::new(Inner {
                capacity,
                running: AtomicUsize::new(0),
                wake: Mutex::new(None),
            }),
        }
    }

    /// Gives the host what asks the app's window for a frame, which every job calls when it
    /// reports and when it ends.
    pub fn set_waker(&self, wake: Waker) {
        *self
            .inner
            .wake
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(wake);
    }

    /// How many jobs run now.
    #[must_use]
    pub fn running(&self) -> usize {
        self.inner.running.load(Ordering::Acquire)
    }

    /// Starts `work` on a thread as `spec` says.
    ///
    /// # Errors
    ///
    /// [`JobStartError::Full`] when `capacity` jobs run, [`JobStartError::Thread`] when the
    /// thread cannot start (the browser starts none).
    pub fn start<T, E, F>(
        &self,
        spec: JobSpec<'_>,
        work: F,
    ) -> Result<HostedJob<T, E>, JobStartError>
    where
        T: Send + 'static,
        E: Send + 'static,
        F: FnOnce(&JobControl) -> Result<T, E> + Send + 'static,
    {
        let inner = &self.inner;
        if inner
            .running
            .try_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                (n < inner.capacity).then_some(n + 1)
            })
            .is_err()
        {
            return Err(JobStartError::Full);
        }
        let progress = Arc::new(AtomicUsize::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let ended = Arc::new(Ended::default());
        let (send, answer) = mpsc::channel();
        let host = Arc::clone(inner);
        let control = JobControl {
            progress: Arc::clone(&progress),
            cancel: Arc::clone(&cancel),
            wake: Arc::new(move || host.wake()),
        };
        let host = Arc::clone(inner);
        let done = Arc::clone(&ended);
        let mut builder = std::thread::Builder::new().name(spec.name.to_string());
        if let Some(stack) = spec.stack {
            builder = builder.stack_size(stack);
        }
        let started = builder.spawn(move || {
            // The count and the end are given back however the work ends, a panic included.
            let _end = EndGuard { host, ended: done };
            let made = work(&control);
            // The starter may be gone: nobody reads the answer then.
            let _ = send.send(made);
        });
        if let Err(e) = started {
            inner.running.fetch_sub(1, Ordering::AcqRel);
            return Err(JobStartError::Thread(e));
        }
        Ok(HostedJob {
            total: spec.total,
            progress,
            cancel,
            ended,
            answer,
            read: false,
        })
    }
}

/// Whether a job's thread has ended, which another job may wait for.
#[derive(Default)]
struct Ended {
    done: Mutex<bool>,
    changed: Condvar,
}

/// Gives back a job's place on the host and says its thread ended, as the thread ends.
struct EndGuard {
    host: Arc<Inner>,
    ended: Arc<Ended>,
}

impl Drop for EndGuard {
    fn drop(&mut self) {
        self.host.running.fetch_sub(1, Ordering::AcqRel);
        *self
            .ended
            .done
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = true;
        self.ended.changed.notify_all();
        self.host.wake();
    }
}

/// The end of a job's thread, waited for apart from its answer ([`HostedJob::ending`]).
#[derive(Clone)]
pub struct JobEnding(Arc<Ended>);

impl JobEnding {
    /// Waits until the job's thread has ended.
    pub fn wait(&self) {
        let mut done = self.0.done.lock().unwrap_or_else(PoisonError::into_inner);
        while !*done {
            done = self
                .0
                .changed
                .wait(done)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Whether the job's thread has ended.
    #[must_use]
    pub fn is_done(&self) -> bool {
        *self.0.done.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A job a [`JobHost`] runs, as its starter follows it: `T` is what it makes, `E` why it
/// failed. Dropping it cancels the job at its next check.
pub struct HostedJob<T, E> {
    total: usize,
    progress: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
    ended: Arc<Ended>,
    answer: Receiver<Result<T, E>>,
    read: bool,
}

impl<T, E> HostedJob<T, E> {
    /// How far the job is.
    #[must_use]
    pub fn progress(&self) -> JobProgress {
        JobProgress {
            done: self.progress.load(Ordering::Relaxed).min(self.total),
            total: self.total,
        }
    }

    /// The job's end once it has ended, given once; `None` while it runs and after its end
    /// was read.
    pub fn poll(&mut self) -> Option<JobEnd<T, E>> {
        if self.read {
            return None;
        }
        let end = match self.answer.try_recv() {
            Ok(Ok(made)) => JobEnd::Done(made),
            Ok(Err(why)) => JobEnd::Failed(why),
            Err(TryRecvError::Disconnected) => JobEnd::Interrupted,
            Err(TryRecvError::Empty) => return None,
        };
        self.read = true;
        Some(end)
    }

    /// The end of the job's thread, which stays to be waited for after the job is dropped.
    #[must_use]
    pub fn ending(&self) -> JobEnding {
        JobEnding(Arc::clone(&self.ended))
    }
}

impl<T, E> Drop for HostedJob<T, E> {
    /// A job dropped before its end stops at its next check.
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};

    use super::*;

    const SPEC: JobSpec<'static> = JobSpec {
        name: "test job",
        total: 1,
        stack: None,
    };

    /// Reads `job`'s end, waiting up to five seconds.
    fn end_of<T, E>(job: &mut HostedJob<T, E>) -> JobEnd<T, E> {
        let start = Instant::now();
        loop {
            if let Some(end) = job.poll() {
                return end;
            }
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "the job never ended"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn a_job_ends_once_and_wakes_the_app() {
        let host = JobHost::new(2);
        let (woke, woken) = channel();
        let woke = Mutex::new(woke);
        host.set_waker(Arc::new(move || {
            let _ = woke.lock().unwrap_or_else(PoisonError::into_inner).send(());
        }));
        let mut job = host.start(SPEC, |_| Ok::<_, ()>(7)).unwrap();
        assert_eq!(end_of(&mut job), JobEnd::Done(7));
        assert!(job.poll().is_none(), "the end is given once");
        job.ending().wait();
        assert_eq!(host.running(), 0);
        assert!(woken.recv_timeout(Duration::from_secs(5)).is_ok());
    }

    #[test]
    fn a_full_host_starts_nothing_until_a_job_ends() {
        let host = JobHost::new(1);
        let (go, wait) = channel::<()>();
        let wait = Mutex::new(wait);
        let mut first = host
            .start(SPEC, move |_| {
                let _ = wait.lock().unwrap_or_else(PoisonError::into_inner).recv();
                Ok::<_, ()>(())
            })
            .unwrap();
        assert!(matches!(
            host.start(SPEC, |_| Ok::<_, ()>(())),
            Err(JobStartError::Full)
        ));
        go.send(()).unwrap();
        assert_eq!(end_of(&mut first), JobEnd::Done(()));
        first.ending().wait();
        assert!(host.start(SPEC, |_| Ok::<_, ()>(())).is_ok());
    }

    #[test]
    fn a_job_that_panics_ends_interrupted_and_gives_its_place_back() {
        let host = JobHost::new(1);
        let mut job = host
            .start(SPEC, |_| -> Result<(), ()> { panic!("the work fails") })
            .unwrap();
        assert_eq!(end_of(&mut job), JobEnd::Interrupted);
        job.ending().wait();
        assert_eq!(host.running(), 0);
    }

    #[test]
    fn a_dropped_job_is_cancelled_and_its_end_can_still_be_waited_for() {
        let host = JobHost::new(1);
        let job = host
            .start(SPEC, |control| {
                let start = Instant::now();
                while !control.cancelled() {
                    assert!(start.elapsed() < Duration::from_secs(5), "never cancelled");
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err::<(), _>("cancelled")
            })
            .unwrap();
        let ending = job.ending();
        drop(job);
        ending.wait();
        assert!(ending.is_done());
        assert_eq!(host.running(), 0);
    }
}
