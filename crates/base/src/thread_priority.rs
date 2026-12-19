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

#[cfg(target_vendor = "apple")]
pub fn lower_current(priority: Priority) -> bool {
    let class = match priority {
        Priority::Utility => libc::qos_class_t::QOS_CLASS_UTILITY,
        Priority::Background => libc::qos_class_t::QOS_CLASS_BACKGROUND,
    };

    unsafe { libc::pthread_set_qos_class_self_np(class, 0) == 0 }
}

#[cfg(any(target_os = "android", target_os = "linux"))]
pub fn lower_current(priority: Priority) -> bool {
    let nice = match priority {
        Priority::Utility => UTILITY_NICE,
        Priority::Background => BACKGROUND_NICE,
    };
    let thread = unsafe { libc::gettid() };

    unsafe { libc::setpriority(libc::PRIO_PROCESS, thread as libc::id_t, nice) == 0 }
}

#[cfg(not(any(target_vendor = "apple", target_os = "android", target_os = "linux")))]
pub fn lower_current(_priority: Priority) -> bool {
    false
}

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
