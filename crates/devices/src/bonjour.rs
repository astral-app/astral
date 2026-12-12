pub const BRIDGE_SERVICE: &str = "_astral-bridge._tcp";

pub fn txt_record(entries: &[(&str, &str)]) -> Vec<u8> {
    entries
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .filter(|entry| entry.len() <= usize::from(u8::MAX))
        .flat_map(|entry| {
            let mut bytes = vec![entry.len() as u8];
            bytes.extend_from_slice(entry.as_bytes());
            bytes
        })
        .collect()
}

#[cfg(target_os = "macos")]
mod system {
    use core::ffi::{c_char, c_void};
    use std::ffi::CString;

    type ServiceRef = *mut c_void;

    unsafe extern "C" {
        fn DNSServiceRegister(
            service: *mut ServiceRef,
            flags: u32,
            interface: u32,
            name: *const c_char,
            kind: *const c_char,
            domain: *const c_char,
            host: *const c_char,
            port: u16,
            text_length: u16,
            text: *const c_void,
            reply: *const c_void,
            context: *mut c_void,
        ) -> i32;
        fn DNSServiceRefDeallocate(service: ServiceRef);
    }

    pub struct Advertisement(ServiceRef);

    unsafe impl Send for Advertisement {}

    impl Drop for Advertisement {
        fn drop(&mut self) {
            unsafe { DNSServiceRefDeallocate(self.0) };
        }
    }

    pub fn advertise(name: &str, port: u16, text: &[u8]) -> Option<Advertisement> {
        let name = CString::new(name).ok()?;
        let kind = CString::new(super::BRIDGE_SERVICE).ok()?;
        let text_length = u16::try_from(text.len()).ok()?;
        let mut service: ServiceRef = core::ptr::null_mut();
        let status = unsafe {
            DNSServiceRegister(
                &mut service,
                0,
                0,
                name.as_ptr(),
                kind.as_ptr(),
                core::ptr::null(),
                core::ptr::null(),
                port.to_be(),
                text_length,
                text.as_ptr().cast(),
                core::ptr::null(),
                core::ptr::null_mut(),
            )
        };

        (status == 0 && !service.is_null()).then_some(Advertisement(service))
    }
}

#[cfg(not(target_os = "macos"))]
mod system {
    pub struct Advertisement;

    pub fn advertise(_: &str, _: u16, _: &[u8]) -> Option<Advertisement> {
        None
    }
}

pub use system::{Advertisement, advertise};
