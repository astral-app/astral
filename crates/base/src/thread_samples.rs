use std::time::Duration;

pub struct ThreadTime {
    pub id: u64,
    pub name: String,
    pub cpu: Duration,
}

#[cfg(target_vendor = "apple")]
mod platform {
    use std::ffi::CStr;
    use std::time::Duration;

    use super::ThreadTime;

    const NAME_LENGTH: usize = 64;

    unsafe extern "C" {
        static mach_task_self_: libc::mach_port_t;
        fn pthread_from_mach_thread_np(thread: libc::mach_port_t) -> libc::pthread_t;
        fn mach_port_deallocate(
            task: libc::mach_port_t,
            name: libc::mach_port_t,
        ) -> libc::kern_return_t;
    }

    fn name_of(thread: libc::mach_port_t) -> String {
        let handle = unsafe { pthread_from_mach_thread_np(thread) };

        if handle == 0 {
            return String::new();
        }

        let mut buffer = [0 as libc::c_char; NAME_LENGTH];
        let status = unsafe { libc::pthread_getname_np(handle, buffer.as_mut_ptr(), NAME_LENGTH) };

        if status != 0 {
            return String::new();
        }

        unsafe { CStr::from_ptr(buffer.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    }

    fn cpu_of(thread: libc::mach_port_t) -> Option<Duration> {
        let mut info = std::mem::MaybeUninit::<libc::thread_basic_info>::zeroed();
        let mut count = libc::THREAD_BASIC_INFO_COUNT;

        let status = unsafe {
            libc::thread_info(
                thread,
                libc::THREAD_BASIC_INFO as libc::thread_flavor_t,
                info.as_mut_ptr().cast(),
                &mut count,
            )
        };

        if status != libc::KERN_SUCCESS {
            return None;
        }

        let info = unsafe { info.assume_init() };

        let micros = |time: libc::time_value_t| {
            u64::try_from(time.seconds).unwrap_or(0) * 1_000_000
                + u64::try_from(time.microseconds).unwrap_or(0)
        };

        Some(Duration::from_micros(
            micros(info.user_time) + micros(info.system_time),
        ))
    }

    fn id_of(thread: libc::mach_port_t) -> Option<u64> {
        let mut info = std::mem::MaybeUninit::<libc::thread_identifier_info>::zeroed();
        let mut count = libc::THREAD_IDENTIFIER_INFO_COUNT;

        let status = unsafe {
            libc::thread_info(
                thread,
                libc::THREAD_IDENTIFIER_INFO as libc::thread_flavor_t,
                info.as_mut_ptr().cast(),
                &mut count,
            )
        };

        (status == libc::KERN_SUCCESS).then(|| unsafe { info.assume_init() }.thread_id)
    }

    pub fn current_id() -> u64 {
        let mut id = 0;
        unsafe { libc::pthread_threadid_np(0, &mut id) };
        id
    }

    pub fn threads() -> Vec<ThreadTime> {
        let task = unsafe { mach_task_self_ };
        let mut list: libc::thread_act_array_t = std::ptr::null_mut();
        let mut count: libc::mach_msg_type_number_t = 0;

        if unsafe { libc::task_threads(task, &mut list, &mut count) } != libc::KERN_SUCCESS {
            return Vec::new();
        }

        let ports = unsafe { std::slice::from_raw_parts(list, count as usize) };
        let found = ports
            .iter()
            .filter_map(|thread| {
                Some(ThreadTime {
                    id: id_of(*thread)?,
                    name: name_of(*thread),
                    cpu: cpu_of(*thread)?,
                })
            })
            .collect();

        for thread in ports {
            unsafe { mach_port_deallocate(task, *thread) };
        }

        unsafe {
            libc::vm_deallocate(
                task,
                list as libc::vm_address_t,
                count as usize * std::mem::size_of::<libc::thread_act_t>(),
            )
        };

        found
    }
}

#[cfg(any(target_os = "android", target_os = "linux"))]
mod platform {
    use std::time::Duration;

    use super::ThreadTime;

    fn cpu_of(task: &std::path::Path) -> Option<Duration> {
        let text = std::fs::read_to_string(task.join("schedstat")).ok()?;
        let nanos = text.split_whitespace().next()?.parse::<u64>().ok()?;

        Some(Duration::from_nanos(nanos))
    }

    pub fn current_id() -> u64 {
        u64::try_from(unsafe { libc::gettid() }).unwrap_or(0)
    }

    pub fn threads() -> Vec<ThreadTime> {
        std::fs::read_dir("/proc/self/task")
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                let id = entry.file_name().to_str()?.parse::<u64>().ok()?;
                let name = std::fs::read_to_string(path.join("comm"))
                    .unwrap_or_default()
                    .trim()
                    .to_owned();

                Some(ThreadTime {
                    id,
                    name,
                    cpu: cpu_of(&path)?,
                })
            })
            .collect()
    }
}

#[cfg(not(any(target_vendor = "apple", target_os = "android", target_os = "linux")))]
mod platform {
    use super::ThreadTime;

    pub fn current_id() -> u64 {
        0
    }

    pub fn threads() -> Vec<ThreadTime> {
        Vec::new()
    }
}

pub fn current_id() -> u64 {
    platform::current_id()
}

pub fn threads() -> Vec<ThreadTime> {
    let current = current_id();

    platform::threads()
        .into_iter()
        .filter(|thread| thread.id != current)
        .collect()
}
