use astral_crash_intake::fixes::{Fix, Verdict, recorded};
use serde_json::json;

fn astral(version: &str) -> Fix {
    Fix {
        addon: None,
        version: version.to_owned(),
    }
}

fn plugin(version: &str) -> Fix {
    Fix {
        addon: Some("astral.valid-user".to_owned()),
        version: version.to_owned(),
    }
}

#[test]
fn only_a_report_from_the_fixed_version_or_later_refutes_a_fix() {
    let environment = json!({
        "astral": "0.36.0",
        "plugin_versions": ["astral.badges@1.0.3", "astral.valid-user@0.0.10"],
    });

    assert!(!astral("0.37.0").is_refuted_by(&environment));
    assert!(astral("0.36.0").is_refuted_by(&environment));
    assert!(astral("0.9.0").is_refuted_by(&environment));
    assert!(!plugin("0.0.11").is_refuted_by(&environment));
    assert!(plugin("0.0.9").is_refuted_by(&environment));
    assert!(!plugin("0.0.9").is_refuted_by(&json!({ "astral": "9.0.0" })));
    assert!(!astral("0.1.0").is_refuted_by(&json!({ "astral": "0.0.1~alpha.3" })));
}

#[test]
fn a_refuted_fix_is_not_recorded_again_but_a_later_one_is() {
    let known = || Verdict {
        fixed: None,
        refuted: Some(astral("0.36.0")),
    };

    assert_eq!(recorded(known(), Some(astral("0.36.0"))), known());
    assert_eq!(
        recorded(known(), Some(astral("0.37.0"))).fixed,
        Some(astral("0.37.0"))
    );
    assert_eq!(recorded(known(), None).fixed, None);
}

#[test]
fn fixes_name_a_plain_version() {
    assert!(astral("0.36.0").is_valid() && plugin("0.0.8").is_valid());
    assert!(!astral("next").is_valid() && !astral("1.2").is_valid());
    assert!(
        !Fix {
            addon: Some("../x y".to_owned()),
            version: "1.0.0".to_owned()
        }
        .is_valid()
    );
}
