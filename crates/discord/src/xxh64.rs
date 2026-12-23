const PRIMES: [u64; 5] = [
    0x9e37_79b1_85eb_ca87,
    0xc2b2_ae3d_27d4_eb4f,
    0x1656_67b1_9e37_79f9,
    0x85eb_ca77_c2b2_ae63,
    0x27d4_eb2f_1656_67c5,
];

const LANE: usize = 8;
const LANES: usize = 4;

fn round(accumulator: u64, input: u64) -> u64 {
    accumulator
        .wrapping_add(input.wrapping_mul(PRIMES[1]))
        .rotate_left(31)
        .wrapping_mul(PRIMES[0])
}

fn long_start(stripes: &[[u8; LANE]]) -> u64 {
    let mut lanes = [
        PRIMES[0].wrapping_add(PRIMES[1]),
        PRIMES[1],
        0,
        0_u64.wrapping_sub(PRIMES[0]),
    ];

    for stripe in stripes.as_chunks::<LANES>().0 {
        for (lane, bytes) in lanes.iter_mut().zip(stripe) {
            *lane = round(*lane, u64::from_le_bytes(*bytes));
        }
    }

    let mixed = lanes
        .iter()
        .zip([1, 7, 12, 18])
        .fold(0_u64, |sum, (lane, turn)| {
            sum.wrapping_add(lane.rotate_left(turn))
        });

    lanes.iter().fold(mixed, |hash, lane| {
        (hash ^ round(0, *lane))
            .wrapping_mul(PRIMES[0])
            .wrapping_add(PRIMES[3])
    })
}

fn finish(mut hash: u64) -> u64 {
    hash = (hash ^ hash >> 33).wrapping_mul(PRIMES[1]);
    hash = (hash ^ hash >> 29).wrapping_mul(PRIMES[2]);

    hash ^ hash >> 32
}

pub fn hash(data: &[u8]) -> u64 {
    let (words, rest) = data.as_chunks::<LANE>();
    let striped = words.len() / LANES * LANES;

    let start = if striped == 0 {
        PRIMES[4]
    } else {
        long_start(&words[..striped])
    };

    let mut hash = start.wrapping_add(data.len() as u64);

    for word in &words[striped..] {
        hash = (hash ^ round(0, u64::from_le_bytes(*word)))
            .rotate_left(27)
            .wrapping_mul(PRIMES[0])
            .wrapping_add(PRIMES[3]);
    }

    let (half, tail) = rest.as_chunks::<4>();

    for word in half {
        hash = (hash ^ u64::from(u32::from_le_bytes(*word)).wrapping_mul(PRIMES[0]))
            .rotate_left(23)
            .wrapping_mul(PRIMES[1])
            .wrapping_add(PRIMES[2]);
    }

    for byte in tail {
        hash = (hash ^ u64::from(*byte).wrapping_mul(PRIMES[4]))
            .rotate_left(11)
            .wrapping_mul(PRIMES[0]);
    }

    finish(hash)
}
