#[cfg(target_os = "macos")]
mod system {
    use std::ffi::{CStr, c_char, c_void};

    const UTF8: u32 = 0x0800_0100;
    const NAME_CAPACITY: usize = 256;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringGetCString(
            string: *const c_void,
            buffer: *mut c_char,
            capacity: isize,
            encoding: u32,
        ) -> u8;
        fn CFRelease(object: *const c_void);
    }

    #[link(name = "SystemConfiguration", kind = "framework")]
    unsafe extern "C" {
        fn SCDynamicStoreCopyLocalHostName(store: *const c_void) -> *const c_void;
    }

    pub fn local_host_name() -> Option<String> {
        let name = unsafe { SCDynamicStoreCopyLocalHostName(std::ptr::null()) };

        if name.is_null() {
            return None;
        }

        let mut buffer = [0 as c_char; NAME_CAPACITY];
        let copied =
            unsafe { CFStringGetCString(name, buffer.as_mut_ptr(), NAME_CAPACITY as isize, UTF8) };
        unsafe { CFRelease(name) };

        (copied != 0).then(|| {
            unsafe { CStr::from_ptr(buffer.as_ptr()) }
                .to_string_lossy()
                .into_owned()
        })
    }
}

#[cfg(not(target_os = "macos"))]
mod system {
    const NAME_CAPACITY: usize = 256;

    pub fn local_host_name() -> Option<String> {
        let mut buffer = [0u8; NAME_CAPACITY];
        let status = unsafe { libc::gethostname(buffer.as_mut_ptr().cast(), buffer.len()) };

        if status != 0 {
            return None;
        }

        let end = buffer.iter().position(|byte| *byte == 0)?;
        let name = String::from_utf8_lossy(&buffer[..end]);

        name.split('.').next().map(str::to_owned)
    }
}

pub fn local_host_name() -> Option<String> {
    system::local_host_name()
}
