use std::ffi::c_void;

#[cfg(target_arch = "x86_64")]
const NEAR_STEP: usize = 16 << 20;
#[cfg(target_arch = "x86_64")]
const NEAR_TRIES: usize = 128;
#[cfg(target_arch = "x86_64")]
const NEAR_LIMIT: u64 = 0x7000_0000;

pub fn page_size() -> usize {
    unsafe { libc::sysconf(libc::_SC_PAGESIZE) as usize }
}

fn map_at(hint: usize, size: usize) -> Option<usize> {
    let address = unsafe {
        libc::mmap(
            hint as *mut c_void,
            size,
            libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC,
            libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
            -1,
            0,
        )
    };

    (address != libc::MAP_FAILED).then_some(address as usize)
}

#[cfg(target_arch = "x86_64")]
fn unmap(address: usize, size: usize) {
    unsafe { libc::munmap(address as *mut c_void, size) };
}

#[cfg(target_arch = "aarch64")]
pub fn allocate(size: usize) -> Option<usize> {
    map_at(0, size)
}

#[cfg(target_arch = "x86_64")]
pub fn allocate_near(target: usize, size: usize) -> Option<usize> {
    for step in 1..=NEAR_TRIES {
        for hint in [
            target.checked_sub(step * NEAR_STEP),
            target.checked_add(step * NEAR_STEP),
        ]
        .into_iter()
        .flatten()
        {
            let Some(address) = map_at(hint & !(page_size() - 1), size) else {
                continue;
            };

            if (address as u64).abs_diff(target as u64) < NEAR_LIMIT {
                return Some(address);
            }

            unmap(address, size);
        }
    }

    None
}

fn protect(address: usize, length: usize, protection: libc::c_int) -> bool {
    let page = page_size();
    let start = address & !(page - 1);
    let end = (address + length).div_ceil(page) * page;

    unsafe { libc::mprotect(start as *mut c_void, end - start, protection) == 0 }
}

#[cfg(target_arch = "aarch64")]
pub fn flush(address: usize, length: usize) {
    const LINE: usize = 64;
    let start = address & !(LINE - 1);

    for line in (start..address + length).step_by(LINE) {
        unsafe { std::arch::asm!("dc cvau, {0}", in(reg) line) };
    }

    unsafe { std::arch::asm!("dsb ish") };

    for line in (start..address + length).step_by(LINE) {
        unsafe { std::arch::asm!("ic ivau, {0}", in(reg) line) };
    }

    unsafe { std::arch::asm!("dsb ish", "isb") };
}

#[cfg(not(target_arch = "aarch64"))]
pub fn flush(_address: usize, _length: usize) {}

pub fn write_code(address: usize, bytes: &[u8]) -> bool {
    let writable = libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC;

    if !protect(address, bytes.len(), writable) {
        return false;
    }

    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), address as *mut u8, bytes.len()) };
    flush(address, bytes.len());
    protect(address, bytes.len(), libc::PROT_READ | libc::PROT_EXEC)
}

pub fn write_fresh(address: usize, bytes: &[u8]) {
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), address as *mut u8, bytes.len()) };
    flush(address, bytes.len());
}
