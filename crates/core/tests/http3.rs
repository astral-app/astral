use astral_core::network::http3::{advertised_age, preferred, remember};

#[test]
fn reads_h3_on_the_same_port_from_alt_svc() {
    assert_eq!(advertised_age("h3=\":443\"; ma=86400"), Some(86400));
    assert_eq!(advertised_age("h3-29=\":443\", h3=\":443\""), Some(86400));
    assert_eq!(advertised_age("h3=\":443\"; ma=99999999"), Some(7 * 86400));
    assert_eq!(advertised_age("h3=\":8443\"; ma=60"), None);
    assert_eq!(advertised_age("h2=\"alt.example:443\""), None);
    assert_eq!(advertised_age("h3=\":443\"; ma=0"), None);
}

#[test]
fn remembers_and_clears_advertised_hosts() {
    remember("h3.example", "h3=\":443\"; ma=60");
    assert!(preferred("h3.example"));
    remember("h3.example", "clear");
    assert!(!preferred("h3.example"));
    assert!(!preferred("never.example"));
}
