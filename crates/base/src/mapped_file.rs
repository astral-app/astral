use std::path::Path;

pub struct MappedFile {
    #[cfg(unix)]
    address: *mut core::ffi::c_void,
    #[cfg(unix)]
    length: usize,
    #[cfg(not(unix))]
    bytes: Vec<u8>,
}

#[cfg(unix)]
impl MappedFile {
    /// Reads a file through the page cache, so a large one does not count against the app's memory limit.
    /// The file must not shrink while it is mapped.
    pub fn open(path: &Path) -> Option<Self> {
        use std::os::fd::AsRawFd;

        let file = std::fs::File::open(path).ok()?;
        let length = usize::try_from(file.metadata().ok()?.len()).ok()?;

        if length == 0 {
            return None;
        }

        let address = unsafe {
            libc::mmap(
                core::ptr::null_mut(),
                length,
                libc::PROT_READ,
                libc::MAP_PRIVATE,
                file.as_raw_fd(),
                0,
            )
        };

        (address != libc::MAP_FAILED).then_some(Self { address, length })
    }

    pub fn bytes(&self) -> &[u8] {
        unsafe { core::slice::from_raw_parts(self.address.cast(), self.length) }
    }
}

#[cfg(unix)]
impl Drop for MappedFile {
    fn drop(&mut self) {
        unsafe { libc::munmap(self.address, self.length) };
    }
}

#[cfg(not(unix))]
impl MappedFile {
    pub fn open(path: &Path) -> Option<Self> {
        std::fs::read(path)
            .ok()
            .filter(|bytes| !bytes.is_empty())
            .map(|bytes| Self { bytes })
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}
