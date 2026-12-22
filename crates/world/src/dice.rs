const XORSHIFT_LEFT: u32 = 13;
const XORSHIFT_RIGHT: u32 = 7;
const XORSHIFT_LAST: u32 = 17;
const NONZERO_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
const PER_MILLE: u64 = 1000;

#[derive(Clone, Debug)]
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(match seed ^ NONZERO_SEED {
            0 => NONZERO_SEED,
            state => state,
        })
    }

    pub fn roll(&mut self) -> u64 {
        self.0 ^= self.0 << XORSHIFT_LEFT;
        self.0 ^= self.0 >> XORSHIFT_RIGHT;
        self.0 ^= self.0 << XORSHIFT_LAST;
        self.0
    }

    pub fn below(&mut self, sides: u64) -> u64 {
        self.roll() % sides.max(1)
    }

    pub fn index(&mut self, length: usize) -> usize {
        self.below(length as u64) as usize
    }

    pub fn chance(&mut self, per_mille: u64) -> bool {
        self.below(PER_MILLE) < per_mille
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        items.get(self.index(items.len()))
    }
}
