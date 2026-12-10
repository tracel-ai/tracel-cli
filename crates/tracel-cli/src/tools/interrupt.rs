//! Ctrl-C, SIGTERM and SIGHUP, for the steps that can stop cleanly on one.
//!
//! A step that can stop cleanly, such as a transfer, calls [`watch`] and asks the [`Watch`]
//! it gets whether it was [`interrupted`](Watch::interrupted). While any watch lives, the
//! first signal only sets that flag, so the step can stop and clean up after itself, and a
//! second signal ends the process at once. With no watch alive a signal ends the process at
//! once, as it would without a handler.
//!
//! The process has room for one handler, and `tracel run` installs its own, so a command
//! either watches or runs a program, never both.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use anyhow::Context;

/// The exit code a shell reports for a process Ctrl-C ended, which is what a signal
/// without a handler leaves.
pub const EXIT_CODE: i32 = 130;

/// What the process does on a signal.
#[derive(Debug, PartialEq, Eq)]
pub enum Reaction {
    /// Go on: a step that watches stops on its own.
    Continue,
    /// End at once.
    Exit,
}

/// What signals have asked of the steps that watch.
#[derive(Default)]
pub struct Interrupt {
    watching: AtomicUsize,
    requested: AtomicBool,
}

impl Interrupt {
    /// Start watching. The first watch to start after none was alive clears an earlier
    /// request.
    pub fn watch(self: &Arc<Self>) -> Watch {
        if self.watching.fetch_add(1, Ordering::SeqCst) == 0 {
            self.requested.store(false, Ordering::SeqCst);
        }
        Watch {
            interrupt: Arc::clone(self),
        }
    }

    /// Record a signal and say what the process does about it.
    pub fn signalled(&self) -> Reaction {
        if self.watching.load(Ordering::SeqCst) == 0 || self.requested.swap(true, Ordering::SeqCst)
        {
            Reaction::Exit
        } else {
            Reaction::Continue
        }
    }
}

/// A step's claim to stop on a signal rather than be ended by it, for as long as it lives.
pub struct Watch {
    interrupt: Arc<Interrupt>,
}

impl Watch {
    /// Whether a signal asked the watching steps to stop.
    pub fn interrupted(&self) -> bool {
        self.interrupt.requested.load(Ordering::SeqCst)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.interrupt.watching.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Watch for signals, installing the process's handler the first time.
pub fn watch() -> anyhow::Result<Watch> {
    static PROCESS: OnceLock<Arc<Interrupt>> = OnceLock::new();

    if let Some(interrupt) = PROCESS.get() {
        return Ok(interrupt.watch());
    }
    let interrupt = Arc::new(Interrupt::default());
    let handler = Arc::clone(&interrupt);
    ctrlc::set_handler(move || {
        if handler.signalled() == Reaction::Exit {
            std::process::exit(EXIT_CODE);
        }
    })
    .context("Can't handle termination signals")?;
    Ok(PROCESS.get_or_init(|| interrupt).watch())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_no_watch_when_signalled_then_the_process_exits() {
        let interrupt = Arc::new(Interrupt::default());

        assert_eq!(interrupt.signalled(), Reaction::Exit);
    }

    #[test]
    fn given_a_watch_when_signalled_then_the_step_is_asked_to_stop_and_the_process_goes_on() {
        let interrupt = Arc::new(Interrupt::default());
        let watch = interrupt.watch();

        let reaction = interrupt.signalled();

        assert_eq!(reaction, Reaction::Continue);
        assert!(watch.interrupted());
    }

    #[test]
    fn given_a_step_asked_to_stop_when_signalled_again_then_the_process_exits() {
        let interrupt = Arc::new(Interrupt::default());
        let _watch = interrupt.watch();
        interrupt.signalled();

        assert_eq!(interrupt.signalled(), Reaction::Exit);
    }

    #[test]
    fn given_a_dropped_watch_when_signalled_then_the_process_exits() {
        let interrupt = Arc::new(Interrupt::default());
        drop(interrupt.watch());

        assert_eq!(interrupt.signalled(), Reaction::Exit);
    }

    #[test]
    fn given_two_watches_when_one_is_dropped_then_the_other_still_catches_a_signal() {
        let interrupt = Arc::new(Interrupt::default());
        let kept = interrupt.watch();
        drop(interrupt.watch());

        let reaction = interrupt.signalled();

        assert_eq!(reaction, Reaction::Continue);
        assert!(kept.interrupted());
    }

    #[test]
    fn given_an_earlier_request_when_a_new_watch_starts_then_it_is_not_interrupted() {
        let interrupt = Arc::new(Interrupt::default());
        let first = interrupt.watch();
        interrupt.signalled();
        drop(first);

        let second = interrupt.watch();

        assert!(!second.interrupted());
    }
}
