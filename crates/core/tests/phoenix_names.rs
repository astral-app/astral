use astral_core::app::phoenix_names::found_in;

const PART: usize = 1 << 20;

#[test]
fn a_name_is_found_from_either_end_and_across_parts() {
    let mut image = vec![b'x'; PART * 3];
    image[PART - 4..PART + 4].copy_from_slice(b"MSG_SEEN");

    for backwards in [false, true] {
        assert!(found_in(&image, "MSG_SEEN", backwards));
        assert!(!found_in(&image, "MSG_LOST", backwards));
        assert!(!found_in(&[], "MSG_SEEN", backwards));
    }
}
