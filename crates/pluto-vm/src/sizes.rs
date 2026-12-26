use crate::table::Table;
use crate::value::{Closure, Native, Upvalue};
use crate::vm::Coroutine;

pub(crate) const POINTER: usize = 8;

macro_rules! sizes {
    ($($name:ident: $type:ty = $bytes:literal;)*) => {
        $(
            /// What a 64-bit phone uses, which 32-bit builds count too so a limit means the same everywhere.
            pub(crate) const $name: usize = if cfg!(target_pointer_width = "64") {
                size_of::<$type>()
            } else {
                $bytes
            };
        )*

        #[cfg(all(test, target_pointer_width = "64"))]
        mod tests {
            use super::*;

            #[test]
            fn the_sizes_32_bit_builds_count_are_those_of_a_phone() {
                $(assert_eq!($name, $bytes, stringify!($name));)*
            }
        }
    };
}

sizes! {
    TABLE: Table = 120;
    CLOSURE: Closure = 48;
    UPVALUE: Upvalue = 24;
    COROUTINE: Coroutine = 144;
    NATIVE: Native = 88;
}
