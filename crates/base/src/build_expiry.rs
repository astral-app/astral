pub const BUILD_EXPIRED_LOG: &[u8] = b"build expired: disconnecting";
pub const RETURN_NOT_EXPIRING: [u8; 8] = [0x1F, 0x01, 0x00, 0xB9, 0xC0, 0x03, 0x5F, 0xD6];

const RESULT_REGISTER: u32 = 8;
const LAST_SCRATCH_REGISTER: u32 = 18;
const ZERO_REGISTER: u32 = 31;
const EXPIRY_WINDOW_HIGH: u32 = 0x72a9_0320;
const NAG_WINDOW_HIGH: u32 = 0x72a4_8180;
const ADDRESS_PAIR_REACH: usize = 4;
const BRANCH_LINK_MASK: u32 = 0xfc00_0000;
const BRANCH_LINK: u32 = 0x9400_0000;
const PAGE_ADDRESS_MASK: u32 = 0x9f00_0000;
const PAGE_ADDRESS: u32 = 0x9000_0000;
const ADD_IMMEDIATE_MASK: u32 = 0xffc0_0000;
const ADD_IMMEDIATE: u32 = 0x9100_0000;
const MOVE_REGISTER_MASK: u32 = 0xffe0_ffe0;
const MOVE_REGISTER: u32 = 0xaa00_03e0;

pub struct Code<'a> {
    pub bytes: &'a [u8],
    pub address: u64,
    pub starts: &'a [u64],
}

impl Code<'_> {
    fn words(&self) -> &[[u8; 4]] {
        self.bytes.as_chunks::<4>().0
    }

    fn start_of(&self, address: u64) -> Option<u64> {
        let after = self.starts.partition_point(|start| *start <= address);

        after.checked_sub(1).map(|index| self.starts[index])
    }

    fn body(&self, start: u64) -> Option<&[[u8; 4]]> {
        let after = self.starts.partition_point(|entry| *entry <= start);
        let end = self
            .starts
            .get(after)
            .copied()
            .unwrap_or(self.address + self.bytes.len() as u64);
        let first = usize::try_from(start.checked_sub(self.address)? / 4).ok()?;
        let last = usize::try_from(end.checked_sub(self.address)? / 4).ok()?;

        self.words().get(first..last)
    }
}

fn branch_target(pc: u64, word: u32) -> Option<u64> {
    if word & BRANCH_LINK_MASK != BRANCH_LINK {
        return None;
    }

    let mut immediate = i64::from(word & 0x03ff_ffff);

    if immediate & (1 << 25) != 0 {
        immediate -= 1 << 26;
    }

    Some(pc.wrapping_add((immediate * 4) as u64))
}

fn address_reference(words: &[[u8; 4]], index: usize, pc: u64) -> Option<u64> {
    let word = u32::from_le_bytes(words[index]);

    if word & PAGE_ADDRESS_MASK != PAGE_ADDRESS {
        return None;
    }

    let register = word & 31;
    let mut immediate = i64::from((((word >> 5) & 0x7ffff) << 2) | ((word >> 29) & 3));

    if immediate & (1 << 20) != 0 {
        immediate -= 1 << 21;
    }

    let page = (pc & !0xfff).wrapping_add((immediate << 12) as u64);

    words[index + 1..]
        .iter()
        .take(ADDRESS_PAIR_REACH)
        .map(|add| u32::from_le_bytes(*add))
        .find(|add| add & ADD_IMMEDIATE_MASK == ADD_IMMEDIATE && (add >> 5) & 31 == register)
        .map(|add| page + u64::from((add >> 10) & 0xfff))
}

fn moved_register(word: u32) -> Option<(u32, u32)> {
    (word & MOVE_REGISTER_MASK == MOVE_REGISTER).then_some((word & 31, (word >> 16) & 31))
}

fn is_branch_class(word: u32) -> bool {
    (word >> 26) & 0b111 == 0b101
}

fn is_store(word: u32) -> bool {
    (word >> 25) & 0b0101 == 0b0100 && word & (1 << 22) == 0
}

fn written_register(word: u32) -> Option<u32> {
    (!is_branch_class(word) && !is_store(word)).then_some(word & 31)
}

fn stores_result_tag(word: u32) -> bool {
    matches!(word & 0xffff_ffe0, 0xb900_0100 | 0x3900_0100 | 0x7900_0100)
}

fn holds_word(body: &[[u8; 4]], wanted: u32) -> bool {
    body.iter()
        .any(|word| u32::from_le_bytes(*word) & 0x7fff_ffe0 == wanted)
}

fn is_expiry_state(code: &Code, function: u64) -> bool {
    code.body(function).is_some_and(|body| {
        body.iter()
            .any(|word| stores_result_tag(u32::from_le_bytes(*word)))
            && holds_word(body, EXPIRY_WINDOW_HIGH)
            && holds_word(body, NAG_WINDOW_HIGH)
    })
}

fn first_call(body: &[[u8; 4]], start: u64) -> Option<u64> {
    body.iter().enumerate().find_map(|(index, word)| {
        branch_target(start + index as u64 * 4, u32::from_le_bytes(*word))
    })
}

fn result_forwarding_calls(body: &[[u8; 4]], start: u64) -> Vec<u64> {
    let mut holders = vec![RESULT_REGISTER];
    let mut targets = Vec::new();

    for (index, word) in body.iter().enumerate() {
        let word = u32::from_le_bytes(*word);

        if let Some(target) = branch_target(start + index as u64 * 4, word) {
            if holders.contains(&RESULT_REGISTER) && !targets.contains(&target) {
                targets.push(target);
            }

            holders.retain(|register| *register > LAST_SCRATCH_REGISTER);
            continue;
        }

        if let Some((destination, source)) = moved_register(word) {
            if holders.contains(&source) {
                holders.push(destination);
            } else {
                holders.retain(|register| *register != destination);
            }

            continue;
        }

        if let Some(destination) =
            written_register(word).filter(|register| *register != ZERO_REGISTER)
        {
            holders.retain(|register| *register != destination);
        }
    }

    targets
}

fn referencing_function(code: &Code, literals: &[u64]) -> Option<u64> {
    let words = code.words();
    let mut found = None;

    for index in 0..words.len() {
        let pc = code.address + index as u64 * 4;

        if address_reference(words, index, pc).is_some_and(|target| literals.contains(&target)) {
            let function = code.start_of(pc)?;

            if found.is_some_and(|known| known != function) {
                return None;
            }

            found = Some(function);
        }
    }

    found
}

pub fn locate(code: &Code, literals: &[u64]) -> Option<u64> {
    let disconnect = referencing_function(code, literals)?;
    let coordinator = first_call(code.body(disconnect)?, disconnect)?;
    let candidates: Vec<u64> = result_forwarding_calls(code.body(coordinator)?, coordinator)
        .into_iter()
        .filter(|target| is_expiry_state(code, *target))
        .collect();

    match candidates.as_slice() {
        [state] => Some(*state),
        _ => None,
    }
}
