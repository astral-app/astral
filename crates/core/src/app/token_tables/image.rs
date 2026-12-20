use super::locate::Segment;

#[cfg(any(target_os = "android", target_os = "linux"))]
mod elf {
    use std::ffi::{CStr, c_int, c_void};

    use super::Segment;

    const LIBRARY: &str = "/libapp.so";
    const LOAD: u32 = 1;
    const RELRO: u32 = 0x6474_e552;
    const EXECUTE: u32 = 1;
    const WRITE: u32 = 2;
    const READ: u32 = 4;

    struct Image {
        segments: Vec<Segment>,
    }

    fn protection(flags: u32) -> i32 {
        let mut protection = 0;

        if flags & READ != 0 {
            protection |= libc::PROT_READ;
        }

        if flags & WRITE != 0 {
            protection |= libc::PROT_WRITE;
        }

        if flags & EXECUTE != 0 {
            protection |= libc::PROT_EXEC;
        }

        protection
    }

    fn split_relro(segments: Vec<Segment>, relro: std::ops::Range<usize>) -> Vec<Segment> {
        let mut split = Vec::new();

        for segment in segments {
            let end = segment.start + segment.len;
            let inside = segment.start.max(relro.start)..end.min(relro.end);

            if !segment.holds_pointers || inside.is_empty() {
                split.push(segment);
                continue;
            }

            if segment.start < inside.start {
                split.push(Segment {
                    len: inside.start - segment.start,
                    ..segment.clone()
                });
            }

            split.push(Segment {
                start: inside.start,
                len: inside.end - inside.start,
                protection: libc::PROT_READ,
                ..segment.clone()
            });

            if inside.end < end {
                split.push(Segment {
                    start: inside.end,
                    len: end - inside.end,
                    ..segment
                });
            }
        }

        split
    }

    unsafe extern "C" fn visit(
        info: *mut libc::dl_phdr_info,
        _size: usize,
        out: *mut c_void,
    ) -> c_int {
        let info = unsafe { &*info };

        if info.dlpi_name.is_null()
            || !unsafe { CStr::from_ptr(info.dlpi_name) }
                .to_string_lossy()
                .ends_with(LIBRARY)
        {
            return 0;
        }

        let headers =
            unsafe { std::slice::from_raw_parts(info.dlpi_phdr, usize::from(info.dlpi_phnum)) };

        let bias = info.dlpi_addr as usize;
        let mut segments = Vec::new();
        let mut relro = 0..0;

        for header in headers {
            let start = bias + header.p_vaddr as usize;
            let len = header.p_memsz as usize;

            if header.p_type == LOAD {
                segments.push(Segment {
                    start,
                    len,
                    holds_pointers: header.p_flags & WRITE != 0,
                    protection: protection(header.p_flags),
                });
            } else if header.p_type == RELRO {
                relro = start..start + len;
            }
        }

        let out = unsafe { &mut *out.cast::<Option<Image>>() };
        *out = Some(Image {
            segments: split_relro(segments, relro),
        });
        1
    }

    pub fn phoenix() -> Option<Vec<Segment>> {
        let mut found: Option<Image> = None;
        unsafe { libc::dl_iterate_phdr(Some(visit), (&raw mut found).cast()) };
        found.map(|image| image.segments)
    }
}

#[cfg(target_vendor = "apple")]
mod mach {
    use std::ffi::{CStr, c_char};

    use super::Segment;

    const FRAMEWORK: &str = "/PhoenixFatClient.framework/PhoenixFatClient";
    const SEGMENT_64: u32 = 0x19;
    const READ: i32 = 1;
    const WRITE: i32 = 2;
    const EXECUTE: i32 = 4;
    const SKIPPED: [&str; 2] = ["__PAGEZERO", "__LINKEDIT"];
    const SEALED: [&str; 2] = ["__DATA_CONST", "__AUTH_CONST"];

    #[repr(C)]
    struct Header {
        magic: u32,
        cpu_type: i32,
        cpu_subtype: i32,
        file_type: u32,
        commands: u32,
        commands_size: u32,
        flags: u32,
        reserved: u32,
    }

    #[repr(C)]
    struct Command {
        command: u32,
        size: u32,
    }

    #[repr(C)]
    struct SegmentCommand {
        command: u32,
        size: u32,
        name: [u8; 16],
        address: u64,
        memory_size: u64,
        file_offset: u64,
        file_size: u64,
        maximum_protection: i32,
        initial_protection: i32,
        sections: u32,
        flags: u32,
    }

    unsafe extern "C" {
        fn _dyld_image_count() -> u32;
        fn _dyld_get_image_header(index: u32) -> *const Header;
        fn _dyld_get_image_vmaddr_slide(index: u32) -> isize;
        fn _dyld_get_image_name(index: u32) -> *const c_char;
    }

    fn protection(initial: i32) -> i32 {
        let mut protection = 0;

        if initial & READ != 0 {
            protection |= libc::PROT_READ;
        }

        if initial & WRITE != 0 {
            protection |= libc::PROT_WRITE;
        }

        if initial & EXECUTE != 0 {
            protection |= libc::PROT_EXEC;
        }

        protection
    }

    fn segment_name(name: &[u8; 16]) -> &str {
        let end = name
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(name.len());
        std::str::from_utf8(&name[..end]).unwrap_or_default()
    }

    unsafe fn segments(header: *const Header, slide: isize) -> Vec<Segment> {
        let mut segments = Vec::new();
        let header_ref = unsafe { &*header };
        let mut command = unsafe { header.add(1).cast::<u8>() };

        for _ in 0..header_ref.commands {
            let current = unsafe { &*command.cast::<Command>() };

            if current.command == SEGMENT_64 {
                let segment = unsafe { &*command.cast::<SegmentCommand>() };
                let name = segment_name(&segment.name);

                if !SKIPPED.contains(&name) && segment.memory_size > 0 {
                    let sealed = SEALED.contains(&name);
                    segments.push(Segment {
                        start: (segment.address as isize + slide) as usize,
                        len: segment.memory_size as usize,
                        holds_pointers: segment.initial_protection & WRITE != 0,
                        protection: if sealed {
                            libc::PROT_READ
                        } else {
                            protection(segment.initial_protection)
                        },
                    });
                }
            }

            command = unsafe { command.add(current.size as usize) };
        }

        segments
    }

    pub fn phoenix() -> Option<Vec<Segment>> {
        for index in 0..unsafe { _dyld_image_count() } {
            let name = unsafe { _dyld_get_image_name(index) };

            if name.is_null()
                || !unsafe { CStr::from_ptr(name) }
                    .to_string_lossy()
                    .ends_with(FRAMEWORK)
            {
                continue;
            }

            let header = unsafe { _dyld_get_image_header(index) };

            if header.is_null() {
                return None;
            }

            let slide = unsafe { _dyld_get_image_vmaddr_slide(index) };
            return Some(unsafe { segments(header, slide) });
        }

        None
    }
}

#[cfg(any(target_os = "android", target_os = "linux"))]
pub fn phoenix() -> Option<Vec<Segment>> {
    elf::phoenix()
}

#[cfg(target_vendor = "apple")]
pub fn phoenix() -> Option<Vec<Segment>> {
    mach::phoenix()
}

#[cfg(not(any(target_os = "android", target_os = "linux", target_vendor = "apple")))]
pub fn phoenix() -> Option<Vec<Segment>> {
    None
}
