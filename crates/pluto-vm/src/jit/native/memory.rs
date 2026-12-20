use std::ffi::c_void;

pub(super) struct Executable {
    base: *mut c_void,
    length: usize,
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn sys_icache_invalidate(start: *mut c_void, length: usize);
}

#[cfg(not(target_os = "macos"))]
fn cache_lines() -> (usize, usize) {
    let control: u64;
    unsafe { std::arch::asm!("mrs {}, ctr_el0", out(reg) control, options(nomem, nostack)) };
    let data = 4usize << ((control >> 16) & 0xF);
    let instruction = 4usize << (control & 0xF);
    (data, instruction)
}

#[cfg(not(target_os = "macos"))]
fn synchronise_caches(base: *mut c_void, length: usize) {
    let (data_line, instruction_line) = cache_lines();
    let start = base as usize;
    let end = start + length;
    for line in (start & !(data_line - 1)..end).step_by(data_line) {
        unsafe { std::arch::asm!("dc cvau, {}", in(reg) line, options(nostack)) };
    }
    unsafe { std::arch::asm!("dsb ish", options(nostack)) };
    for line in (start & !(instruction_line - 1)..end).step_by(instruction_line) {
        unsafe { std::arch::asm!("ic ivau, {}", in(reg) line, options(nostack)) };
    }
    unsafe { std::arch::asm!("dsb ish", "isb", options(nostack)) };
}

fn flush(base: *mut c_void, length: usize) {
    #[cfg(target_os = "macos")]
    unsafe {
        sys_icache_invalidate(base, length)
    };
    #[cfg(not(target_os = "macos"))]
    synchronise_caches(base, length);
}

fn page_size() -> usize {
    match unsafe { libc::sysconf(libc::_SC_PAGESIZE) } {
        size if size > 0 => size as usize,
        _ => 1 << 14,
    }
}

impl Executable {
    pub(super) fn new(words: &[u32]) -> Option<Executable> {
        let bytes = std::mem::size_of_val(words);
        let page = page_size();
        let length = bytes.div_ceil(page).max(1) * page;
        let base = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                length,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANON,
                -1,
                0,
            )
        };

        if base == libc::MAP_FAILED {
            return None;
        }

        let memory = Executable { base, length };
        unsafe { std::ptr::copy_nonoverlapping(words.as_ptr(), base.cast::<u32>(), words.len()) };

        if unsafe { libc::mprotect(base, length, libc::PROT_READ | libc::PROT_EXEC) } != 0 {
            return None;
        }

        flush(base, bytes);
        Some(memory)
    }

    pub(super) fn at(&self, offset: usize) -> *const u8 {
        unsafe { self.base.cast::<u8>().add(offset) }
    }
}

impl Drop for Executable {
    fn drop(&mut self) {
        unsafe { libc::munmap(self.base, self.length) };
    }
}
