//! Keeps a panic to the cop or the file that it happened in.

use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Once;

/// What the reason starts with if a file, or a cop's code, was given up for a panic.
pub(crate) const PANICKED: &str = "RustyCop panicked";

#[derive(Debug, Default)]
pub(crate) struct Panic {
    pub(crate) message: String,
    pub(crate) thrown_at: String,
}

/// On one line, for a panic that is ours and not a cop's.
impl std::fmt::Display for Panic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = self.message.replace('\n', " ");
        write!(f, "{PANICKED}: {message} ({})", self.thrown_at)
    }
}

thread_local! {
    static IS_QUIET: Cell<bool> = const { Cell::new(false) };
    /// The last one since a `Quiet`.
    static PANIC: RefCell<Option<Panic>> = const { RefCell::new(None) };
}

impl Panic {
    /// The one that was just caught under a `Quiet`.
    pub(super) fn take() -> Self {
        PANIC.take().unwrap_or_default()
    }
}

/// Does `work`, unless it panics. What it was changing may then be half done.
pub(crate) fn guarded<R>(work: impl FnOnce() -> R) -> Result<R, Panic> {
    let _quiet = Quiet::start();
    catch_unwind(AssertUnwindSafe(work)).map_err(|_| Panic::take())
}

/// While it lives, a panic on this thread is kept instead of printed.
pub(super) struct Quiet {
    /// Whether there is another around it.
    is_inner: bool,
}

impl Quiet {
    pub(super) fn start() -> Self {
        static HOOK: Once = Once::new();
        HOOK.call_once(|| {
            let print = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                if !IS_QUIET.get() {
                    return print(info);
                }
                let message = info.payload_as_str().unwrap_or("panicked");
                let thrown_at = info.location().map(ToString::to_string);
                PANIC.set(Some(Panic {
                    message: message.to_owned(),
                    thrown_at: thrown_at.unwrap_or_default(),
                }));
            }));
        });
        Self {
            is_inner: IS_QUIET.replace(true),
        }
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        IS_QUIET.set(self.is_inner);
        // Nobody else will tell of it.
        if !self.is_inner
            && std::thread::panicking()
            && let Some(panic) = PANIC.take()
        {
            eprintln!("{} ({})", panic.message, panic.thrown_at);
        }
    }
}
