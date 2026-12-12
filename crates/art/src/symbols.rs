use std::collections::HashMap;
use std::ffi::{CStr, c_int, c_void};
use std::os::fd::AsRawFd;

use crate::elf::Elf;

const LIBRARY: &str = "/libart.so";

pub struct Symbols {
    bias: usize,
    found: HashMap<&'static str, u64>,
}

struct Loaded {
    bias: usize,
    path: String,
}

unsafe extern "C" fn remember_art(
    info: *mut libc::dl_phdr_info,
    _size: libc::size_t,
    out: *mut c_void,
) -> c_int {
    let info = unsafe { &*info };

    if info.dlpi_name.is_null() {
        return 0;
    }

    let path = unsafe { CStr::from_ptr(info.dlpi_name) }.to_string_lossy();

    if !path.ends_with(LIBRARY) {
        return 0;
    }

    let out = unsafe { &mut *out.cast::<Option<Loaded>>() };
    *out = Some(Loaded {
        bias: info.dlpi_addr as usize,
        path: path.into_owned(),
    });
    1
}

fn loaded_art() -> Option<Loaded> {
    let mut found: Option<Loaded> = None;
    unsafe { libc::dl_iterate_phdr(Some(remember_art), (&raw mut found).cast()) };
    found
}

struct Mapping {
    address: *mut c_void,
    size: usize,
}

impl Mapping {
    fn open(path: &str) -> Result<Self, String> {
        let file = std::fs::File::open(path).map_err(|error| format!("{path}: {error}"))?;
        let size = file
            .metadata()
            .map_err(|error| format!("{path}: {error}"))?
            .len() as usize;
        let address = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                size,
                libc::PROT_READ,
                libc::MAP_PRIVATE,
                file.as_raw_fd(),
                0,
            )
        };

        if address == libc::MAP_FAILED {
            return Err(format!("{path}: {}", std::io::Error::last_os_error()));
        }

        Ok(Self { address, size })
    }

    fn bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.address.cast(), self.size) }
    }
}

impl Drop for Mapping {
    fn drop(&mut self) {
        unsafe { libc::munmap(self.address, self.size) };
    }
}

impl Symbols {
    pub fn load(groups: &[Vec<&'static str>]) -> Result<Self, String> {
        let art = loaded_art().ok_or("libart.so is not loaded")?;
        let file = Mapping::open(&art.path)?;
        let elf = Elf::parse(file.bytes()).ok_or("libart.so is not a 64-bit ELF file")?;
        let mut found = elf.exported(&groups.concat());
        let missing: Vec<&'static str> = groups
            .iter()
            .filter(|group| !group.iter().any(|name| found.contains_key(name)))
            .flat_map(|group| group.iter().copied())
            .collect();

        if !missing.is_empty() {
            found.extend(elf.hidden(&missing));
        }

        Ok(Self {
            bias: art.bias,
            found,
        })
    }

    pub fn address(&self, name: &str) -> Option<usize> {
        self.found
            .get(name)
            .map(|value| self.bias + *value as usize)
    }
}
