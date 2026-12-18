#[cfg(target_os = "ios")]
mod platform {
    use core::ffi::{c_char, c_void};
    use std::ffi::CString;
    use std::sync::OnceLock;

    const INTERVAL_BEGIN: u8 = 1;
    const INTERVAL_END: u8 = 2;
    const PUBLIC_STRING: u8 = 0x22;
    const HAS_NON_SCALAR: u8 = 0x02;
    const POINTER_BYTES: u8 = 8;

    unsafe extern "C" {
        static __dso_handle: u8;
        fn os_log_create(subsystem: *const c_char, category: *const c_char) -> *mut c_void;
        fn os_signpost_enabled(log: *mut c_void) -> bool;
        fn os_signpost_id_generate(log: *mut c_void) -> u64;
        fn _os_signpost_emit_with_name_impl(
            dso: *const c_void,
            log: *mut c_void,
            kind: u8,
            id: u64,
            name: *const c_char,
            format: *const c_char,
            buffer: *mut u8,
            size: u32,
        );
    }

    struct Log(*mut c_void);

    unsafe impl Send for Log {}
    unsafe impl Sync for Log {}

    static LOG: OnceLock<Log> = OnceLock::new();

    fn log() -> *mut c_void {
        LOG.get_or_init(|| {
            Log(unsafe { os_log_create(c"app.astral".as_ptr(), c"plugins".as_ptr()) })
        })
        .0
    }

    fn emit(kind: u8, id: u64, format: &core::ffi::CStr, buffer: &mut [u8]) {
        unsafe {
            _os_signpost_emit_with_name_impl(
                (&raw const __dso_handle).cast(),
                log(),
                kind,
                id,
                c"plugin".as_ptr(),
                format.as_ptr(),
                buffer.as_mut_ptr(),
                buffer.len() as u32,
            );
        }
    }

    pub struct Interval(Option<u64>);

    pub fn begin(label: impl FnOnce() -> String) -> Interval {
        let log = log();

        if log.is_null() || !unsafe { os_signpost_enabled(log) } {
            return Interval(None);
        }

        let Ok(text) = CString::new(label()) else {
            return Interval(None);
        };
        let id = unsafe { os_signpost_id_generate(log) };
        let address = (text.as_ptr() as u64).to_ne_bytes();
        let mut buffer = [0u8; 12];
        buffer[..4].copy_from_slice(&[HAS_NON_SCALAR, 1, PUBLIC_STRING, POINTER_BYTES]);
        buffer[4..].copy_from_slice(&address);
        emit(INTERVAL_BEGIN, id, c"%{public}s", &mut buffer);

        Interval(Some(id))
    }

    impl Drop for Interval {
        fn drop(&mut self) {
            if let Some(id) = self.0 {
                emit(INTERVAL_END, id, c"", &mut [0u8; 2]);
            }
        }
    }
}

#[cfg(target_os = "android")]
mod platform {
    use core::ffi::c_char;
    use std::ffi::CString;

    #[link(name = "android")]
    unsafe extern "C" {
        fn ATrace_isEnabled() -> bool;
        fn ATrace_beginSection(name: *const c_char);
        fn ATrace_endSection();
    }

    pub struct Interval(bool);

    pub fn begin(label: impl FnOnce() -> String) -> Interval {
        if !unsafe { ATrace_isEnabled() } {
            return Interval(false);
        }

        let Ok(name) = CString::new(format!("astral {}", label())) else {
            return Interval(false);
        };
        unsafe { ATrace_beginSection(name.as_ptr()) };

        Interval(true)
    }

    impl Drop for Interval {
        fn drop(&mut self) {
            if self.0 {
                unsafe { ATrace_endSection() };
            }
        }
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod platform {
    pub struct Interval;

    pub fn begin(_: impl FnOnce() -> String) -> Interval {
        Interval
    }
}

pub use platform::Interval;

pub fn interval(label: impl FnOnce() -> String) -> Interval {
    platform::begin(label)
}
