#[path = "../../src/tag.rs"]
mod tag;

#[path = "../../src/cursor.rs"]
pub mod cursor;

#[cfg(kani)]
mod proofs {
    use super::cursor::{Cursor, MAX_DEPTH};

    const LENGTH: usize = 8;

    #[kani::proof]
    fn taking_never_moves_past_the_end() {
        let bytes: [u8; LENGTH] = kani::any();
        let offset: usize = kani::any();
        let count: usize = kani::any();
        let mut cursor = Cursor::new(&bytes, offset);
        let before = cursor.offset();
        let taken = cursor.take(count);

        assert!(cursor.failed() || cursor.offset() <= LENGTH);

        if let Some(taken) = taken {
            assert_eq!(taken.len(), count);
            assert_eq!(cursor.offset(), before + count);
        }
    }

    #[kani::proof]
    #[kani::unwind(10)]
    fn skipping_a_value_at_the_deepest_level_stays_in_bounds() {
        let bytes: [u8; LENGTH] = kani::any();
        let mut cursor = Cursor::new(&bytes, 0);
        cursor.skip_tagged(MAX_DEPTH);

        assert!(cursor.failed() || cursor.offset() <= LENGTH);
    }

    #[kani::proof]
    #[kani::unwind(10)]
    fn skipping_properties_stays_in_bounds() {
        let bytes: [u8; 6] = kani::any();
        let mut cursor = Cursor::new(&bytes, 0);
        cursor.skip_properties();

        assert!(cursor.failed() || cursor.offset() <= bytes.len());
    }
}
