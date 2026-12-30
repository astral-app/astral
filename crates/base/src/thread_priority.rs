use std::cell::Cell;
use std::io;
use std::thread::JoinHandle;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Priority {
    Utility,
    Background,
}

#[cfg(any(target_os = "android", target_os = "linux"))]
const UTILITY_NICE: libc::c_int = 10;

#[cfg(any(target_os = "android", target_os = "linux"))]
const BACKGROUND_NICE: libc::c_int = 19;

thread_local! {
    static LOWERED: Cell<Option<Priority>> = const { Cell::new(None) };
}

pub fn is_lowered() -> bool {
    LOWERED.get().is_some()
}

pub fn lower_current(priority: Priority) -> bool {
    LOWERED.set(Some(priority));

    set_current(priority)
}

#[cfg(target_vendor = "apple")]
fn set_current(priority: Priority) -> bool {
    let class = match priority {
        Priority::Utility => libc::qos_class_t::QOS_CLASS_UTILITY,
        Priority::Background => libc::qos_class_t::QOS_CLASS_BACKGROUND,
    };

    unsafe { libc::pthread_set_qos_class_self_np(class, 0) == 0 }
}

#[cfg(any(target_os = "android", target_os = "linux"))]
fn set_current(priority: Priority) -> bool {
    let nice = nice_of(priority);
    let thread = unsafe { libc::gettid() };

    unsafe { libc::setpriority(libc::PRIO_PROCESS, thread as libc::id_t, nice) == 0 }
}

#[cfg(not(any(target_vendor = "apple", target_os = "android", target_os = "linux")))]
fn set_current(_priority: Priority) -> bool {
    false
}

#[cfg(any(target_os = "android", target_os = "linux"))]
fn nice_of(priority: Priority) -> libc::c_int {
    match priority {
        Priority::Utility => UTILITY_NICE,
        Priority::Background => BACKGROUND_NICE,
    }
}

/// A thread that runs at a lowered priority. It must not end while a boost of it lasts.
#[derive(Clone, Copy)]
pub struct Lowered {
    #[cfg(target_vendor = "apple")]
    thread: libc::pthread_t,
    #[cfg(any(target_os = "android", target_os = "linux"))]
    thread: libc::pid_t,
    #[cfg(any(target_os = "android", target_os = "linux"))]
    priority: Priority,
}

impl Lowered {
    pub fn current() -> Option<Self> {
        LOWERED.get().map(Self::this_thread)
    }

    #[cfg(target_vendor = "apple")]
    fn this_thread(_: Priority) -> Self {
        Self {
            thread: unsafe { libc::pthread_self() },
        }
    }

    #[cfg(any(target_os = "android", target_os = "linux"))]
    fn this_thread(priority: Priority) -> Self {
        Self {
            thread: unsafe { libc::gettid() },
            priority,
        }
    }

    #[cfg(not(any(target_vendor = "apple", target_os = "android", target_os = "linux")))]
    fn this_thread(_: Priority) -> Self {
        Self {}
    }
}

#[cfg(target_vendor = "apple")]
mod boosting {
    use core::ffi::{c_int, c_void};
    use core::ptr::NonNull;

    unsafe extern "C" {
        fn pthread_override_qos_class_start_np(
            thread: libc::pthread_t,
            class: libc::qos_class_t,
            relative: c_int,
        ) -> *mut c_void;
        fn pthread_override_qos_class_end_np(boost: *mut c_void) -> c_int;
    }

    pub struct Boost(NonNull<c_void>);

    unsafe impl Send for Boost {}

    impl Boost {
        pub fn begin(lowered: super::Lowered) -> Option<Self> {
            let class = libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE;

            NonNull::new(unsafe { pthread_override_qos_class_start_np(lowered.thread, class, 0) })
                .map(Self)
        }

        pub fn end(self) {
            unsafe { pthread_override_qos_class_end_np(self.0.as_ptr()) };
        }
    }
}

#[cfg(any(target_os = "android", target_os = "linux"))]
mod boosting {
    fn set_nice(thread: libc::pid_t, nice: libc::c_int) -> bool {
        unsafe { libc::setpriority(libc::PRIO_PROCESS, thread as libc::id_t, nice) == 0 }
    }

    pub struct Boost(super::Lowered);

    impl Boost {
        pub fn begin(lowered: super::Lowered) -> Option<Self> {
            set_nice(lowered.thread, 0).then_some(Self(lowered))
        }

        pub fn end(self) {
            set_nice(self.0.thread, super::nice_of(self.0.priority));
        }
    }
}

#[cfg(not(any(target_vendor = "apple", target_os = "android", target_os = "linux")))]
mod boosting {
    pub struct Boost;

    impl Boost {
        pub fn begin(_: super::Lowered) -> Option<Self> {
            None
        }

        pub fn end(self) {}
    }
}

pub use boosting::Boost;

pub fn spawn<T: Send + 'static>(
    name: &str,
    priority: Priority,
    job: impl FnOnce() -> T + Send + 'static,
) -> io::Result<JoinHandle<T>> {
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            lower_current(priority);
            job()
        })
}
