const ACCESS_SUFFIX: &[u8] = b"-phoenix-app-access";
pub const EXPERIMENT_NAME_LENGTH: u64 = 7 + ACCESS_SUFFIX.len() as u64;

pub fn experiment_offsets(bytes: &[u8]) -> impl Iterator<Item = usize> + '_ {
    bytes
        .windows(7 + ACCESS_SUFFIX.len())
        .enumerate()
        .filter_map(|(offset, name)| {
            let continues = bytes.get(offset + name.len()) == Some(&b'-');

            (!continues
                && name[7..] == *ACCESS_SUFFIX
                && name[4] == b'-'
                && name[..4].iter().all(u8::is_ascii_digit)
                && name[5..7].iter().all(u8::is_ascii_digit))
            .then_some(offset)
        })
}

pub const MAX_EVALUATORS: usize = 2;
pub const RETURN_TRUE: [u8; 8] = [0x20, 0x00, 0x80, 0x52, 0xc0, 0x03, 0x5f, 0xd6];

pub fn decode_address_reference(words: &[[u8; 4]], index: usize, base: u64) -> Option<u64> {
    let word = u32::from_le_bytes(*words.get(index)?);

    if word & 0x9f00_0000 != 0x9000_0000 {
        return None;
    }

    let register = word & 31;
    let immediate = ((((word >> 5) & 0x7ffff) << 2) | ((word >> 29) & 3)) as i32;
    let immediate = i64::from(immediate << 11 >> 11);
    let page = ((base + index as u64 * 4) & !0xfff).wrapping_add((immediate << 12) as u64);

    words[index + 1..].iter().take(4).find_map(|add| {
        let add = u32::from_le_bytes(*add);
        (add & 0xffc0_0000 == 0x9100_0000 && (add >> 5) & 31 == register)
            .then(|| page + u64::from((add >> 10) & 0xfff))
    })
}

fn decode_fallthrough_guard(words: &[[u8; 4]]) -> Option<Vec<u32>> {
    let prefix = words.get(..words.len().min(20))?;
    let end = prefix.windows(4).position(|tail| {
        let load = u32::from_le_bytes(tail[0]);
        let branch = u32::from_le_bytes(tail[1]);
        (load & 0xffc0_0000 == 0x3940_0000 || load & 0xffe0_0c00 == 0x3860_0800)
            && branch & 0xfff8_001f == 0x3600_0000 | (load & 31)
            && (branch >> 5) & 0x3fff == 3
            && u32::from_le_bytes(tail[2]) == 0x5280_0040
            && u32::from_le_bytes(tail[3]) == 0xd65f_03c0
    })? + 4;
    let signature = prefix.get(2..end)?;
    let checks = signature
        .windows(2)
        .enumerate()
        .filter(|(index, check)| {
            let compare = u32::from_le_bytes(check[0]);
            let branch = u32::from_le_bytes(check[1]);
            (compare & 0xffff_fc1f == 0xf100_081f || compare & 0xffff_fc1f == 0xb100_041f)
                && branch & 0xff00_001f == 0x5400_0000
                && 2 + index + 1 + ((branch >> 5) & 0x7ffff) as usize == end - 2
        })
        .count();

    (checks == 2).then(|| {
        signature
            .iter()
            .map(|word| u32::from_le_bytes(*word))
            .collect()
    })
}

const PATCHED_WORDS: usize = RETURN_TRUE.len() / 4;
const RETURN_NONE: [u32; 2] = [0x5280_0040, 0xd65f_03c0];

struct Encoding {
    mask: u32,
    value: u32,
}

impl Encoding {
    fn matches(&self, word: u32) -> bool {
        word & self.mask == self.value
    }
}

const STACK_ALLOCATE: Encoding = Encoding {
    mask: 0xff80_03ff,
    value: 0xd100_03ff,
};

const FRAME_PAIR_STORE: Encoding = Encoding {
    mask: 0xffc0_7fff,
    value: 0xa980_7bfd,
};

const BRANCH_CONDITIONAL: Encoding = Encoding {
    mask: 0xff00_0010,
    value: 0x5400_0000,
};

const COMPARE_AND_BRANCH: Encoding = Encoding {
    mask: 0x7e00_0000,
    value: 0x3400_0000,
};

const TEST_AND_BRANCH: Encoding = Encoding {
    mask: 0x7e00_0000,
    value: 0x3600_0000,
};

const IMMEDIATE_SHIFT: u32 = 5;
const WIDE_OFFSET_BITS: u32 = 19;
const NARROW_OFFSET_BITS: u32 = 14;

fn opens_frame(word: u32) -> bool {
    STACK_ALLOCATE.matches(word) || FRAME_PAIR_STORE.matches(word)
}

fn branch_offset(word: u32, bits: u32) -> (i64, u32) {
    let field = (1 << bits) - 1;
    let raw = (word >> IMMEDIATE_SHIFT) & field;
    let unused = u32::BITS - bits;
    let offset = i64::from(((raw << unused) as i32) >> unused);

    (offset, word & !(field << IMMEDIATE_SHIFT))
}

fn conditional_branch(word: u32) -> Option<(i64, u32)> {
    if BRANCH_CONDITIONAL.matches(word) || COMPARE_AND_BRANCH.matches(word) {
        return Some(branch_offset(word, WIDE_OFFSET_BITS));
    }

    TEST_AND_BRANCH
        .matches(word)
        .then(|| branch_offset(word, NARROW_OFFSET_BITS))
}

fn decode_early_return_guard(words: &[[u8; 4]]) -> Option<Vec<u32>> {
    let words: Vec<u32> = words.iter().map(|word| u32::from_le_bytes(*word)).collect();
    let end = words.iter().take(24).position(|word| opens_frame(*word))?;
    let mut target = None;
    let mut branches = 0;
    let mut signature = Vec::with_capacity(end);

    for (index, word) in words[..end].iter().enumerate().skip(PATCHED_WORDS) {
        let Some((offset, masked)) = conditional_branch(*word) else {
            signature.push(*word);
            continue;
        };

        let destination = index as i64 + offset;

        if *target.get_or_insert(destination) != destination {
            return None;
        }

        branches += 1;
        signature.push(masked);
    }

    let target = usize::try_from(target?).ok()?;
    let returns_none = words.get(target..target + 2) == Some(&RETURN_NONE[..]);

    (branches >= 2 && returns_none).then_some(signature)
}

fn decode_guard(words: &[[u8; 4]]) -> Option<Vec<u32>> {
    decode_fallthrough_guard(words).or_else(|| decode_early_return_guard(words))
}

pub fn evaluators(
    text: &[u8],
    base: u64,
    starts: &[u64],
    descriptors: &[u64],
) -> Result<Vec<u64>, String> {
    let words = text.as_chunks::<4>().0;
    let mut candidates = Vec::new();
    let mut bodies = Vec::new();

    for (index, start) in starts.iter().enumerate() {
        let Some(offset) = start
            .checked_sub(base)
            .and_then(|offset| usize::try_from(offset / 4).ok())
        else {
            continue;
        };

        let end = starts
            .get(index + 1)
            .copied()
            .unwrap_or(base + text.len() as u64);

        let Some(length) = end
            .checked_sub(*start)
            .and_then(|length| usize::try_from(length / 4).ok())
        else {
            continue;
        };

        let Some(body) = words.get(offset..offset.saturating_add(length)) else {
            continue;
        };

        let anchored = (0..body.len()).any(|instruction| {
            decode_address_reference(body, instruction, *start)
                .is_some_and(|target| descriptors.contains(&target))
        });
        bodies.push((*start, body, anchored));

        let Some(signature) = decode_guard(body) else {
            continue;
        };

        candidates.push((*start, signature, anchored));
    }

    let anchored: Vec<_> = candidates
        .iter()
        .filter(|(_, _, anchored)| *anchored)
        .collect();

    let Some((_, signature, _)) = anchored.first() else {
        return guarded_wrappers(&bodies);
    };

    if anchored.iter().any(|(_, other, _)| other != signature) {
        return Err("Phoenix access experiment has conflicting evaluator guards".into());
    }

    let found: Vec<u64> = candidates
        .iter()
        .filter(|(_, other, _)| other == signature)
        .map(|(start, _, _)| *start)
        .collect();

    if !(1..=MAX_EVALUATORS).contains(&found.len()) {
        return Err(format!(
            "Phoenix access gate has {} validated evaluators; expected 1 to {MAX_EVALUATORS}",
            found.len()
        ));
    }

    Ok(found)
}

const BRANCH_LINK: Encoding = Encoding {
    mask: 0xfc00_0000,
    value: 0x9400_0000,
};
const MAX_WRAPPER_WORDS: usize = 32;
const CALL_OFFSET_BITS: u32 = 26;

fn called_function(start: u64, index: usize, word: u32) -> Option<u64> {
    BRANCH_LINK.matches(word).then(|| {
        let unused = u32::BITS - CALL_OFFSET_BITS;
        let offset = i64::from(((word << unused) as i32) >> unused) * 4;

        start
            .wrapping_add(index as u64 * 4)
            .wrapping_add_signed(offset)
    })
}

fn returns_none_early(body: &[[u8; 4]]) -> bool {
    body.windows(RETURN_NONE.len()).any(|pair| {
        pair.iter()
            .map(|word| u32::from_le_bytes(*word))
            .eq(RETURN_NONE.iter().copied())
    })
}

fn guarded_wrappers(bodies: &[(u64, &[[u8; 4]], bool)]) -> Result<Vec<u64>, String> {
    let anchors: Vec<u64> = bodies
        .iter()
        .filter(|(_, _, anchored)| *anchored)
        .map(|(start, _, _)| *start)
        .collect();

    let wrappers: Vec<u64> = bodies
        .iter()
        .filter(|(_, body, _)| body.len() <= MAX_WRAPPER_WORDS && returns_none_early(body))
        .filter(|(start, body, _)| {
            body.iter().enumerate().any(|(index, word)| {
                called_function(*start, index, u32::from_le_bytes(*word))
                    .is_some_and(|callee| anchors.contains(&callee))
            })
        })
        .map(|(start, _, _)| *start)
        .collect();

    if !(1..=MAX_EVALUATORS).contains(&wrappers.len()) {
        return Err(format!(
            "Phoenix access experiment has no validated evaluator ({} guarded wrappers)",
            wrappers.len()
        ));
    }

    Ok(wrappers)
}

const DEFINITION_NAME_OFFSET: u64 = 0x10;
const LONGEST_ENTRY_DISTANCE: usize = 64;
const GUARDED_WORDS: usize = 64;
const GUARD_BRANCHES: usize = 3;
const RETURN: u32 = 0xd65f_03c0;

const BRANCH: Encoding = Encoding {
    mask: 0xfc00_0000,
    value: 0x1400_0000,
};

fn ends_function(word: u32) -> bool {
    word == RETURN || BRANCH.matches(word)
}

fn entry_before(words: &[[u8; 4]], reference: usize) -> Option<usize> {
    let word = |index: usize| u32::from_le_bytes(words[index]);
    let entry = (reference.saturating_sub(LONGEST_ENTRY_DISTANCE)..reference)
        .rev()
        .find(|index| ends_function(word(*index)))?
        + 1;
    let patched = entry
        .checked_sub(PATCHED_WORDS)
        .filter(|start| words[*start..entry].iter().flatten().eq(RETURN_TRUE.iter()));

    Some(patched.unwrap_or(entry))
}

fn guards_lead_to_none(body: &[[u8; 4]]) -> bool {
    let mut targets: Vec<i64> = body
        .iter()
        .enumerate()
        .take(GUARDED_WORDS)
        .skip(PATCHED_WORDS)
        .map(|(index, word)| (index, u32::from_le_bytes(*word)))
        .take_while(|(_, word)| !ends_function(*word))
        .filter_map(|(index, word)| {
            conditional_branch(word).map(|(offset, _)| index as i64 + offset)
        })
        .collect();
    targets.sort_unstable();

    targets
        .chunk_by(|left, right| left == right)
        .filter(|group| group.len() >= GUARD_BRANCHES)
        .filter_map(|group| body.get(usize::try_from(group[0]).ok()?))
        .any(|word| u32::from_le_bytes(*word) == RETURN_NONE[0])
}

pub fn referencing_evaluators(
    text: &[u8],
    base: u64,
    names: &[u64],
    descriptors: &[u64],
) -> Result<Vec<u64>, String> {
    let words = text.as_chunks::<4>().0;
    let definitions = descriptors
        .iter()
        .filter_map(|descriptor| descriptor.checked_sub(DEFINITION_NAME_OFFSET));
    let targets: Vec<u64> = names.iter().copied().chain(definitions).collect();

    let mut found: Vec<u64> = (0..words.len())
        .filter(|index| {
            decode_address_reference(words, *index, base)
                .is_some_and(|target| targets.contains(&target))
        })
        .filter_map(|reference| entry_before(words, reference))
        .filter(|entry| guards_lead_to_none(&words[*entry..]))
        .map(|entry| base + entry as u64 * 4)
        .collect();
    found.sort_unstable();
    found.dedup();

    if !(1..=MAX_EVALUATORS).contains(&found.len()) {
        return Err(format!(
            "Phoenix access experiment has {} guarded readers; expected 1 to {MAX_EVALUATORS}",
            found.len()
        ));
    }

    Ok(found)
}

const MURMUR_FIRST: u32 = 0xcc9e_2d51;
const MURMUR_SECOND: u32 = 0x1b87_3593;

fn murmur_mix(block: u32) -> u32 {
    block
        .wrapping_mul(MURMUR_FIRST)
        .rotate_left(15)
        .wrapping_mul(MURMUR_SECOND)
}

pub fn murmur3(bytes: &[u8]) -> u32 {
    let (blocks, tail) = bytes.as_chunks::<4>();
    let mut hash = blocks.iter().fold(0u32, |hash, block| {
        (hash ^ murmur_mix(u32::from_le_bytes(*block)))
            .rotate_left(13)
            .wrapping_mul(5)
            .wrapping_add(0xe654_6b64)
    });

    if !tail.is_empty() {
        let block = tail
            .iter()
            .rev()
            .fold(0u32, |block, byte| (block << 8) | u32::from(*byte));
        hash ^= murmur_mix(block);
    }

    hash ^= bytes.len() as u32;
    hash ^= hash >> 16;
    hash = hash.wrapping_mul(0x85eb_ca6b);
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(0xc2b2_ae35);
    hash ^ (hash >> 16)
}

const MOVE_WIDE_ZERO: Encoding = Encoding {
    mask: 0x7fe0_0000,
    value: 0x5280_0000,
};
const MOVE_WIDE_KEEP_HIGH: Encoding = Encoding {
    mask: 0x7fe0_0000,
    value: 0x72a0_0000,
};
const HASHED_WORDS: usize = 64;
const MOVE_PAIR_DISTANCE: usize = 8;

fn wide_immediate(word: u32) -> u32 {
    (word >> IMMEDIATE_SHIFT) & 0xffff
}

fn materialized_constants(body: &[[u8; 4]]) -> Vec<u32> {
    let words: Vec<u32> = body
        .iter()
        .take(HASHED_WORDS)
        .map(|word| u32::from_le_bytes(*word))
        .collect();

    words
        .iter()
        .enumerate()
        .filter(|(_, word)| MOVE_WIDE_ZERO.matches(**word))
        .filter_map(|(index, low)| {
            words[index + 1..]
                .iter()
                .take(MOVE_PAIR_DISTANCE)
                .find(|high| MOVE_WIDE_KEEP_HIGH.matches(**high) && *high & 31 == low & 31)
                .map(|high| wide_immediate(*high) << 16 | wide_immediate(*low))
        })
        .collect()
}

pub fn hashed_evaluators(
    text: &[u8],
    base: u64,
    starts: &[u64],
    names: &[&[u8]],
) -> Result<Vec<u64>, String> {
    let words = text.as_chunks::<4>().0;
    let hashes: Vec<u32> = names.iter().map(|name| murmur3(name)).collect();
    let mut found = Vec::new();

    for (index, start) in starts.iter().enumerate() {
        let end = starts
            .get(index + 1)
            .copied()
            .unwrap_or(base + text.len() as u64);
        let Some(body) = start
            .checked_sub(base)
            .zip(end.checked_sub(*start))
            .and_then(|(offset, length)| {
                let offset = usize::try_from(offset / 4).ok()?;
                words.get(offset..offset.checked_add(usize::try_from(length / 4).ok()?)?)
            })
        else {
            continue;
        };

        let names_experiment = materialized_constants(body)
            .iter()
            .any(|constant| hashes.contains(constant));

        if names_experiment && decode_early_return_guard(body).is_some() {
            found.push(*start);
        }
    }

    if !(1..=MAX_EVALUATORS).contains(&found.len()) {
        return Err(format!(
            "Phoenix access experiment has {} guarded hash readers; expected 1 to {MAX_EVALUATORS}",
            found.len()
        ));
    }

    Ok(found)
}
