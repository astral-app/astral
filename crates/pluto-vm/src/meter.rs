use crate::vm::{Error, Vm};

/// How many steps of built-in work cost as much as one instruction. A step is about what one
/// place of a pattern or one item of a list takes.
const STEPS_PER_INSTRUCTION: usize = 16;

const BYTES_PER_STEP: usize = 64;

/// Steps that add up before anything looks at the budget.
const UNSETTLED_STEPS: usize = 1 << 12;

/// More than any budget has, so work of any size is weighed in a moment.
const MAX_SLICES_AT_ONCE: usize = 1 << 14;

/// Something that built-in work is charged to.
pub trait Meter {
    fn charge(&mut self, steps: usize) -> Result<(), Error>;

    /// Charges for bytes that are only copied or compared.
    #[inline(always)]
    fn charge_bytes(&mut self, bytes: usize) -> Result<(), Error> {
        self.charge(bytes / BYTES_PER_STEP)
    }
}

impl Meter for Vm {
    #[inline(always)]
    fn charge(&mut self, steps: usize) -> Result<(), Error> {
        Vm::charge(self, steps)
    }
}

/// A fixed number of steps for work that no program pays for.
pub struct Allowance {
    left: usize,
}

impl Allowance {
    pub fn new(steps: usize) -> Allowance {
        Allowance { left: steps }
    }
}

impl Meter for Allowance {
    fn charge(&mut self, steps: usize) -> Result<(), Error> {
        self.left = self
            .left
            .checked_sub(steps)
            .ok_or_else(|| Error::message("the work takes too long"))?;

        Ok(())
    }
}

impl Vm {
    /// Takes the work of a built-in function from the budget that also pays for instructions.
    /// Call it before the work, or while it goes on, and stop at the error.
    #[inline(always)]
    pub fn charge(&mut self, steps: usize) -> Result<(), Error> {
        self.work = self.work.saturating_add(steps);

        if self.work < UNSETTLED_STEPS {
            return Ok(());
        }

        self.settle_work()
    }

    /// Charges for bytes that are only copied or compared.
    #[inline(always)]
    pub fn charge_bytes(&mut self, bytes: usize) -> Result<(), Error> {
        self.charge(bytes / BYTES_PER_STEP)
    }

    /// Charges for `bytes` that are about to be made, and makes sure they fit.
    #[inline(always)]
    pub(crate) fn charge_result(&mut self, bytes: usize) -> Result<(), Error> {
        self.charge_bytes(bytes)?;
        self.reserve(bytes)
    }

    #[cold]
    #[inline(never)]
    fn settle_work(&mut self) -> Result<(), Error> {
        let work = std::mem::take(&mut self.work);
        let mut instructions = i64::try_from(work / STEPS_PER_INSTRUCTION).unwrap_or(i64::MAX);

        for _ in 0..MAX_SLICES_AT_ONCE {
            let Some(left) = self.left_in_slice() else {
                return Ok(());
            };

            if instructions < left {
                self.spend_in_slice(instructions);
                return Ok(());
            }

            instructions -= left;
            self.count_slice()?;
        }

        Ok(())
    }

    /// Tells the hook that a slice is used up. The program can't pause here, inside a built-in.
    fn count_slice(&mut self) -> Result<(), Error> {
        let unwindable = std::mem::take(&mut self.unwindable);
        let outcome = self.start_slice();
        self.unwindable = unwindable;

        if outcome.is_err() {
            self.owe_a_slice();
        }

        outcome
    }

    /// A quick path drops its error and leaves the work to the full function, which has to fail
    /// again.
    fn owe_a_slice(&mut self) {
        self.work = UNSETTLED_STEPS;
        self.spend_in_slice(self.left_in_slice().map_or(0, |left| left - 1));
    }
}
