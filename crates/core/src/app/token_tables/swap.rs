use std::alloc::Layout;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::locate::{Found, QUAD, Segment};

pub struct Copy {
    pub start: usize,
    pub len: usize,
}

impl Copy {
    pub fn address_of(&self, found: &Found, original: usize) -> usize {
        self.start + (original - found.region.start)
    }
}

struct SealedPage {
    start: usize,
    protection: i32,
    writes: Vec<(usize, usize)>,
}

#[cfg(unix)]
const WRITABLE: i32 = libc::PROT_WRITE;

#[cfg(not(unix))]
const WRITABLE: i32 = 2;

fn page_size() -> usize {
    usize::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).unwrap_or(4096)
}

fn protection_at(segments: &[Segment], address: usize) -> Option<i32> {
    segments
        .iter()
        .find(|segment| address >= segment.start && address < segment.start + segment.len)
        .map(|segment| segment.protection)
}

fn word(address: usize) -> &'static AtomicUsize {
    unsafe { AtomicUsize::from_ptr(address as *mut usize) }
}

fn allocate_copy(found: &Found) -> Result<Copy, String> {
    let len = found.region.end - found.region.start;
    let layout = Layout::from_size_align(len, QUAD)
        .map_err(|error| format!("Failed to lay out {len} bytes of colours: {error}"))?;
    let start = unsafe { std::alloc::alloc(layout) };

    if start.is_null() {
        return Err(format!("Failed to allocate {len} bytes of colours"));
    }

    unsafe { std::ptr::copy_nonoverlapping(found.region.start as *const u8, start, len) };
    Ok(Copy {
        start: start as usize,
        len,
    })
}

type Plan = (Vec<(usize, usize)>, Vec<SealedPage>);

fn plan(found: &Found, segments: &[Segment], copy: &Copy) -> Result<Plan, String> {
    let size = page_size();
    let mut open = Vec::new();
    let mut sealed: Vec<SealedPage> = Vec::new();

    for &address in &found.references {
        let held = word(address).load(Ordering::Acquire);

        if !found.region.contains(&held) {
            return Err(format!(
                "The colour pointer at {address:#x} changed to {held:#x}"
            ));
        }

        let protection = protection_at(segments, address)
            .ok_or_else(|| format!("Failed to find the segment holding {address:#x}"))?;
        let write = (address, copy.address_of(found, held));

        if protection & WRITABLE != 0 {
            open.push(write);
            continue;
        }

        let start = address & !(size - 1);

        match sealed.iter_mut().find(|page| page.start == start) {
            Some(page) => page.writes.push(write),
            None => sealed.push(SealedPage {
                start,
                protection,
                writes: vec![write],
            }),
        }
    }

    Ok((open, sealed))
}

#[cfg(target_vendor = "apple")]
mod sealed {
    use super::SealedPage;

    const FIXED: i32 = 0;
    const OVERWRITE: i32 = 0x4000;
    const INHERIT_COPY: u32 = 1;

    unsafe extern "C" {
        static mach_task_self_: u32;
        fn mach_vm_remap(
            target: u32,
            address: *mut u64,
            size: u64,
            mask: u64,
            flags: i32,
            source: u32,
            source_address: u64,
            copy: u32,
            current: *mut i32,
            maximum: *mut i32,
            inheritance: u32,
        ) -> i32;
    }

    pub struct Prepared {
        replacement: usize,
        start: usize,
        size: usize,
    }

    impl Drop for Prepared {
        fn drop(&mut self) {
            unsafe { libc::munmap(self.replacement as *mut libc::c_void, self.size) };
        }
    }

    pub unsafe fn prepare(page: &SealedPage, size: usize) -> Result<Prepared, String> {
        let replacement = unsafe {
            libc::mmap(
                core::ptr::null_mut(),
                size,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANON,
                -1,
                0,
            )
        };

        if replacement == libc::MAP_FAILED {
            return Err(format!("Failed to map a copy of page {:#x}", page.start));
        }

        let prepared = Prepared {
            replacement: replacement as usize,
            start: page.start,
            size,
        };

        unsafe {
            std::ptr::copy_nonoverlapping(page.start as *const u8, replacement.cast(), size);
        }

        for &(address, value) in &page.writes {
            let offset = address - page.start;

            unsafe {
                replacement
                    .cast::<u8>()
                    .add(offset)
                    .cast::<usize>()
                    .write(value)
            };
        }

        if unsafe { libc::mprotect(replacement, size, page.protection) } != 0 {
            return Err(format!("Failed to seal the copy of page {:#x}", page.start));
        }

        Ok(prepared)
    }

    pub unsafe fn install(prepared: &Prepared) -> Result<(), String> {
        let task = unsafe { mach_task_self_ };
        let mut target = prepared.start as u64;
        let (mut current, mut maximum) = (0, 0);

        let status = unsafe {
            mach_vm_remap(
                task,
                &raw mut target,
                prepared.size as u64,
                0,
                FIXED | OVERWRITE,
                task,
                prepared.replacement as u64,
                0,
                &raw mut current,
                &raw mut maximum,
                INHERIT_COPY,
            )
        };

        if status != 0 || target != prepared.start as u64 {
            return Err(format!(
                "Failed to replace page {:#x}: kern_return {status}",
                prepared.start
            ));
        }

        Ok(())
    }
}

#[cfg(all(unix, not(target_vendor = "apple")))]
mod sealed {
    use super::{SealedPage, word};
    use std::sync::atomic::Ordering;

    pub struct Prepared<'a> {
        page: &'a SealedPage,
        size: usize,
    }

    fn protect(start: usize, size: usize, protection: i32) -> Result<(), String> {
        match unsafe { libc::mprotect(start as *mut libc::c_void, size, protection) } {
            0 => Ok(()),
            _ => Err(format!(
                "Failed to change protection of page {start:#x}: {}",
                std::io::Error::last_os_error()
            )),
        }
    }

    pub unsafe fn prepare(page: &SealedPage, size: usize) -> Result<Prepared<'_>, String> {
        Ok(Prepared { page, size })
    }

    pub unsafe fn install(prepared: &Prepared<'_>) -> Result<(), String> {
        let page = prepared.page;
        protect(
            page.start,
            prepared.size,
            page.protection | super::WRITABLE,
        )?;

        for &(address, value) in &page.writes {
            word(address).store(value, Ordering::Release);
        }

        protect(page.start, prepared.size, page.protection)
    }
}

#[cfg(not(unix))]
mod sealed {
    use super::SealedPage;

    pub struct Prepared;

    pub unsafe fn prepare(_: &SealedPage, _: usize) -> Result<Prepared, String> {
        Err("This platform cannot change page protection".to_owned())
    }

    pub unsafe fn install(_: &Prepared) -> Result<(), String> {
        Err("This platform cannot change page protection".to_owned())
    }
}

pub unsafe fn repoint(found: &Found, segments: &[Segment]) -> Result<Copy, String> {
    let copy = allocate_copy(found)?;
    let (open, sealed_pages) = plan(found, segments, &copy)?;
    let size = page_size();
    let prepared = sealed_pages
        .iter()
        .map(|page| unsafe { sealed::prepare(page, size) })
        .collect::<Result<Vec<_>, String>>()?;

    let sealed_count: usize = sealed_pages.iter().map(|page| page.writes.len()).sum();

    for page in &prepared {
        unsafe { sealed::install(page) }.map_err(|error| {
            format!(
                "{error} ({} writable and {sealed_count} sealed references)",
                open.len()
            )
        })?;
    }

    for &(address, value) in &open {
        word(address).store(value, Ordering::Release);
    }

    Ok(copy)
}
