use astral_tools::phoenix::{build_expiry_offset, opens_access_gate, patch_access_gate};

#[test]
fn patches_the_access_gate_evaluators() {
    let Ok(path) = std::env::var("ASTRAL_PHOENIX_BINARY") else {
        return;
    };

    let data = std::fs::read(&path).expect("read phoenix binary");
    assert!(opens_access_gate(&data), "gate not located");
    let patched = patch_access_gate(data.clone()).expect("patch");
    assert_eq!(patched.len(), data.len());
    let return_true = [0x20u8, 0x00, 0x80, 0x52, 0xC0, 0x03, 0x5F, 0xD6];
    let changed = patched
        .windows(8)
        .zip(data.windows(8))
        .filter(|(after, before)| after != before && *after == return_true)
        .count();
    println!("patched {changed} evaluator entries to return true");
    assert!(
        (1..=2).contains(&changed),
        "one or two evaluator entries must change"
    );
    assert_eq!(
        patch_access_gate(patched.clone()).expect("patch again"),
        patched
    );
}

#[test]
fn patches_the_build_expiry_check_to_report_not_expiring() {
    let Ok(path) = std::env::var("ASTRAL_PHOENIX_BINARY") else {
        return;
    };

    let data = std::fs::read(&path).expect("read phoenix binary");
    let offset = build_expiry_offset(&data);
    assert_ne!(offset, 0, "build expiry check not located");

    let patched = patch_access_gate(data).expect("patch");
    let not_expiring = [0x1Fu8, 0x01, 0x00, 0xB9, 0xC0, 0x03, 0x5F, 0xD6];
    let start = usize::try_from(offset).expect("offset");
    assert_eq!(&patched[start..start + 8], &not_expiring);
}
