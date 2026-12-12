use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

const ACCESS_FLAGS_OFFSET: usize = 4;
const POINTER: usize = size_of::<usize>();
const ENTRY_POINTS: usize = 2 * POINTER;

const PUBLIC: u32 = 0x1;
const PRIVATE: u32 = 0x2;
const PROTECTED: u32 = 0x4;
const STATIC: u32 = 0x8;
const COMPILE_DONT_BOTHER: u32 = 0x0200_0000;
const FAST_INTERPRETER_INVOKE: u32 = 0x4000_0000;
const INTRINSIC: u32 = 0x8000_0000;

const ANDROID_10: u32 = 29;
const ANDROID_11: u32 = 30;
const ANDROID_12: u32 = 31;
const ANDROID_13: u32 = 33;

#[derive(Debug)]
pub struct Layout {
    size: usize,
    pre_compiled: u32,
    fast_interpreter: u32,
}

static LAYOUT: OnceLock<Layout> = OnceLock::new();

impl Layout {
    pub fn new(size: usize, sdk: u32) -> Option<Self> {
        (size > ACCESS_FLAGS_OFFSET + ENTRY_POINTS && size.is_multiple_of(POINTER)).then(|| Self {
            size,
            pre_compiled: match sdk {
                ..ANDROID_11 => 0,
                ANDROID_11 => 0x0020_0000,
                ANDROID_12.. => 0x0080_0000,
            },
            fast_interpreter: if (ANDROID_10..ANDROID_13).contains(&sdk) {
                FAST_INTERPRETER_INVOKE
            } else {
                0
            },
        })
    }

    pub fn entry_offset(&self) -> usize {
        self.size - POINTER
    }

    pub(crate) fn remember(self) -> &'static Self {
        LAYOUT.get_or_init(|| self)
    }
}

fn layout() -> &'static Layout {
    LAYOUT.get().expect("ArtMethod layout")
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(transparent)]
pub struct ArtMethod(usize);

impl ArtMethod {
    pub fn new(address: usize) -> Option<Self> {
        (address != 0).then_some(Self(address))
    }

    pub fn address(self) -> usize {
        self.0
    }

    fn word(self, offset: usize) -> &'static AtomicUsize {
        unsafe { AtomicUsize::from_ptr((self.0 + offset) as *mut usize) }
    }

    pub fn flags(self) -> u32 {
        self.flag_word().load(Ordering::Relaxed)
    }

    fn flag_word(self) -> &'static AtomicU32 {
        unsafe { AtomicU32::from_ptr((self.0 + ACCESS_FLAGS_OFFSET) as *mut u32) }
    }

    fn change_flags(self, set: u32, clear: u32) {
        self.flag_word()
            .store((self.flags() | set) & !clear, Ordering::Relaxed);
    }

    pub fn is_static(self) -> bool {
        self.flags() & STATIC != 0
    }

    pub fn declaring_class(self) -> usize {
        unsafe { *(self.0 as *const u32) as usize }
    }

    pub fn entry_point(self) -> usize {
        self.word(layout().entry_offset()).load(Ordering::Relaxed)
    }

    pub fn set_entry_point(self, entry: usize) {
        self.word(layout().entry_offset())
            .store(entry, Ordering::Release);
    }

    pub fn clear_intrinsic(self) {
        self.change_flags(0, INTRINSIC);
    }

    pub fn back_up_to(self, backup: Self) {
        let layout = layout();
        self.change_flags(COMPILE_DONT_BOTHER, layout.pre_compiled);
        unsafe {
            std::ptr::copy_nonoverlapping(
                self.0 as *const c_void,
                backup.0 as *mut c_void,
                layout.size,
            );
        }
        self.change_flags(0, layout.fast_interpreter);

        if !backup.is_static() {
            backup.change_flags(PRIVATE, PROTECTED | PUBLIC);
        }
    }
}
