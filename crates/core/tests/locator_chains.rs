use std::cell::Cell;

use astral_core::diagnostics::locate::{Located, VIA_BYTE_PATTERN, VIA_STRING_XREF, first_hit};

#[test]
fn first_hit_names_the_locator_that_found_the_seam() {
    let fallback_ran = Cell::new(false);
    let found = first_hit(&[
        (VIA_STRING_XREF, &|| 0x40),
        (VIA_BYTE_PATTERN, &|| {
            fallback_ran.set(true);
            0x80
        }),
    ]);

    assert_eq!(
        found,
        Located {
            offset: 0x40,
            via: Some(VIA_STRING_XREF)
        }
    );
    assert!(!fallback_ran.get());

    let fell_back = first_hit(&[(VIA_STRING_XREF, &|| 0), (VIA_BYTE_PATTERN, &|| 0x80)]);
    assert_eq!(fell_back.via, Some(VIA_BYTE_PATTERN));

    let missed = first_hit(&[(VIA_STRING_XREF, &|| 0), (VIA_BYTE_PATTERN, &|| 0)]);
    assert_eq!(missed, Located::default());
}
