//! Bounded native render diagnostics. The portable build has no monotonic
//! clock between two calls in the same frame. Never infer GPU time here.
#[derive(Clone, Copy)]
pub(crate) enum Phase {
    Grid,
    Surface,
    Sea,
    Shelves,
    Fall,
    Bank,
    Prepare,
    Submit,
    Spray,
    Inland,
    Lens,
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::Phase;
    use std::fmt::Write;
    use std::sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    };
    use std::time::Instant;

    const NAMES: [&str; 11] = [
        "grid", "surface", "sea", "shelves", "fall", "bank", "prepare", "submit", "spray",
        "inland", "lens",
    ];
    const LIMIT: u32 = 240;
    static ACTIVE: AtomicBool = AtomicBool::new(false);
    static RUN: Mutex<Window> = Mutex::new(Window::empty());

    struct Window {
        open: bool,
        frames: u32,
        held: u32,
        ns: [u64; NAMES.len()],
    }

    impl Window {
        const fn empty() -> Self {
            Self {
                open: false,
                frames: 0,
                held: 0,
                ns: [0; NAMES.len()],
            }
        }
        fn report(&self) -> String {
            let mut out = format!(
                "Flow CPU frames={} held={} us/frame",
                self.frames, self.held
            );
            let denom = f64::from(self.frames.max(1)) * 1000.;
            for (name, ns) in NAMES.into_iter().zip(self.ns) {
                let _ = write!(out, " {name}={:.2}", ns as f64 / denom);
            }
            out
        }
    }

    pub(crate) fn start() -> String {
        let Ok(mut w) = RUN.try_lock() else {
            return "Flow CPU busy".to_owned();
        };
        *w = Window::empty();
        ACTIVE.store(true, Ordering::Release);
        format!("Flow CPU recording {LIMIT} frames")
    }

    pub(crate) fn status() -> String {
        RUN.try_lock()
            .map_or_else(|_| "Flow CPU busy".to_owned(), |w| w.report())
    }

    pub(crate) fn clear() {
        ACTIVE.store(false, Ordering::Release);
        if let Ok(mut w) = RUN.lock() {
            *w = Window::empty();
        }
    }

    // Only count a frame once we have seen the boundary before drawing.
    pub(crate) fn boundary(begin: bool) {
        if ACTIVE.load(Ordering::Acquire)
            && let Ok(mut w) = RUN.lock()
        {
            if begin {
                w.open = true;
            } else if w.open {
                w.open = false;
                w.frames += 1;
                if w.frames >= LIMIT {
                    ACTIVE.store(false, Ordering::Release);
                }
            }
        }
    }

    pub(crate) struct Watch(Option<Instant>);
    impl Watch {
        #[inline]
        pub(crate) fn new() -> Self {
            Self(ACTIVE.load(Ordering::Acquire).then(Instant::now))
        }
        #[inline]
        pub(crate) fn split(&mut self, phase: Phase) {
            if let Some(last) = &mut self.0 {
                let ns = last.elapsed().as_nanos() as u64;
                if let Ok(mut w) = RUN.lock()
                    && w.open
                {
                    w.ns[phase as usize] += ns;
                }
                *last = Instant::now();
            }
        }
        pub(crate) fn held(&self, at_end: bool) {
            if self.0.is_some()
                && at_end
                && let Ok(mut w) = RUN.lock()
                && w.open
            {
                w.held += 1;
            }
        }
    }
    #[cfg(test)]
    #[test]
    fn native_report_normalizes_each_phase_by_all_frames() {
        let mut w = Window::empty();
        w.ns[Phase::Surface as usize] = 4567;
        w.frames = 2;
        assert!(w.report().contains("surface=2.28 sea=0.00"));
        w.frames = 0;
        assert!(!w.report().contains("NaN"));
    }
}

#[cfg(target_arch = "wasm32")]
mod portable {
    use super::Phase;
    pub(crate) fn status() -> String {
        "Flow CPU timing needs a native client".to_owned()
    }
    pub(crate) fn start() -> String {
        status()
    }
    pub(crate) fn clear() {}
    pub(crate) fn boundary(_: bool) {}
    pub(crate) struct Watch;
    impl Watch {
        pub(crate) fn new() -> Self {
            Self
        }
        pub(crate) fn split(&mut self, _: Phase) {}
        pub(crate) fn held(&self, _: bool) {}
    }
}
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::*;
#[cfg(target_arch = "wasm32")]
pub(crate) use portable::*;
