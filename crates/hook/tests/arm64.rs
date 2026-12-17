use astral_hook::arm64::{absolute_jump, hooked_to, relocate};

const FROM: u64 = 0x7000_1000;

fn quad(words: &[u32], at: usize) -> u64 {
    u64::from(words[at]) | u64::from(words[at + 1]) << 32
}

#[test]
fn absolute_jump_loads_x17_and_branches() {
    let words = absolute_jump(0x1122_3344_5566_7788);

    assert_eq!(words[0], 0x5800_0051);
    assert_eq!(words[1], 0xd61f_0220);
    assert_eq!(quad(&words, 2), 0x1122_3344_5566_7788);
}

#[test]
fn plain_instructions_are_copied_and_followed_by_a_jump_back() {
    let prologue = [0xa9bf_7bfd, 0x9100_03fd, 0xd100_43ff, 0xf900_0be0];
    let words = relocate(&prologue, FROM);

    assert_eq!(&words[..4], &prologue);
    assert_eq!(quad(&words, 6), FROM + 16);
}

#[test]
fn branch_with_link_calls_the_absolute_target_and_returns_inline() {
    let words = relocate(&[0x9400_0010], FROM);

    assert_eq!(words[0], 0x5800_0071);
    assert_eq!(words[1], 0xd63f_0220);
    assert_eq!(words[2], 0x1400_0003);
    assert_eq!(quad(&words, 3), FROM + 0x40);
}

#[test]
fn conditional_branch_keeps_its_condition_and_reaches_the_old_target() {
    let words = relocate(&[0x5400_0101], FROM);

    assert_eq!(words[0], 0x5400_0041);
    assert_eq!(words[1], 0x1400_0005);
    assert_eq!(quad(&words, 4), FROM + 32);
}

#[test]
fn adrp_becomes_a_literal_load_of_the_page() {
    let words = relocate(&[0x9000_0010], FROM);

    assert_eq!(words[0], 0x5800_0050);
    assert_eq!(words[1], 0x1400_0003);
    assert_eq!(quad(&words, 2), FROM & !0xfff);
}

#[test]
fn literal_loads_read_through_the_old_address() {
    let words = relocate(&[0x5800_00a0, 0x1c00_0041], FROM);

    assert_eq!(words[0], 0x5800_0060);
    assert_eq!(words[1], 0xf940_0000);
    assert_eq!(quad(&words, 3), FROM + 20);
    assert_eq!(words[5], 0x5800_0071);
    assert_eq!(words[6], 0xbd40_0221);
    assert_eq!(quad(&words, 8), FROM + 4 + 8);
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod execution {
    use super::relocate;

    unsafe extern "C" {
        fn pthread_jit_write_protect_np(enabled: libc::c_int);
        fn sys_icache_invalidate(start: *mut libc::c_void, length: usize);
    }

    struct Jit(*mut u8);

    impl Jit {
        fn new() -> Self {
            let memory = unsafe {
                libc::mmap(
                    std::ptr::null_mut(),
                    16384,
                    libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC,
                    libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_JIT,
                    -1,
                    0,
                )
            };
            assert_ne!(memory, libc::MAP_FAILED);
            Self(memory.cast())
        }

        fn write(&self, offset: usize, words: &[u32]) -> u64 {
            unsafe {
                pthread_jit_write_protect_np(0);
                let at = self.0.add(offset).cast::<u32>();
                std::ptr::copy_nonoverlapping(words.as_ptr(), at, words.len());
                pthread_jit_write_protect_np(1);
                sys_icache_invalidate(at.cast(), words.len() * 4);
                at as u64
            }
        }
    }

    fn function(data: u64) -> Vec<u32> {
        vec![
            0x1000_00c1,
            0x5800_00a0,
            0xb400_0040,
            0x9100_0400,
            0xd65f_03c0,
            0xd503_201f,
            data as u32,
            (data >> 32) as u32,
        ]
    }

    fn call(address: u64) -> u64 {
        let entry: extern "C" fn() -> u64 = unsafe { std::mem::transmute(address as usize) };
        entry()
    }

    #[test]
    fn relocated_prologue_behaves_like_the_original() {
        for (data, expected) in [(40, 41), (0, 0)] {
            let jit = Jit::new();
            let original = jit.write(0, &function(data));
            let prologue = function(data)[..4].to_vec();
            let trampoline = jit.write(8192, &relocate(&prologue, original));

            assert_eq!(call(original), expected);
            assert_eq!(call(trampoline), expected);
        }
    }
}

#[test]
fn hooks_of_other_frameworks_are_followed_to_where_they_lead() {
    let page_and_offset = [0x9000_0011, 0x9101_0231, 0xd61f_0220, 0xd503_201f];
    let near = [0x1400_0010, 0xd503_201f, 0xd503_201f, 0xd503_201f];

    assert_eq!(
        hooked_to(absolute_jump(0x7111_2222_3333), FROM),
        Some(0x7111_2222_3333)
    );
    assert_eq!(hooked_to(page_and_offset, FROM), Some(FROM + 0x40));
    assert_eq!(hooked_to(near, FROM), Some(FROM + 0x40));
}

#[test]
fn an_untouched_function_is_not_taken_for_a_hook() {
    assert_eq!(
        hooked_to([0xa9bf_7bfd, 0x9100_03fd, 0xd100_43ff, 0xf900_0be0], FROM),
        None
    );
    assert_eq!(
        hooked_to([0x9000_0010, 0x9101_0210, 0xf940_0211, 0xd61f_0220], FROM),
        None
    );
}
