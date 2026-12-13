use astral_core::plugins::sigstore;
use astral_tools::attestation::unsnappy;

const SNAPPY_BUNDLE: &[u8] = include_bytes!("fixtures/gh-provenance.json.sn");
const ATTESTED_DEB: &str = "eef63efde703127117947baa68b4b21d29b3959a839a5ff131bcbad5e1967ba2";

fn digest(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).unwrap())
        .collect()
}

#[test]
fn a_snappy_bundle_from_github_unpacks_and_verifies() {
    let bundle = unsnappy(SNAPPY_BUNDLE).expect("bundle unpacks");

    assert_eq!(bundle.first(), Some(&b'{'));
    assert!(sigstore::verify_attestation(
        "cli/cli",
        "deployment.yml",
        &digest(ATTESTED_DEB),
        &bundle
    ));
}

#[test]
fn truncated_snappy_data_is_rejected() {
    assert!(unsnappy(&SNAPPY_BUNDLE[..SNAPPY_BUNDLE.len() / 2]).is_none());
    assert!(unsnappy(&[]).is_none());
}

#[test]
fn a_back_reference_before_the_start_is_rejected() {
    assert!(unsnappy(&[4, 0b0000_0001, 1]).is_none());
}
