use core::ffi::c_int;

use astral_wire::format::{MAX_SPANS, Span, wire_scan};
use astral_wire::insert::{note_profile_request, set_own_user};
use astral_wire::out::{AstralWireBuffer, Out};

use astral_wire::profile_tabs::{
    Registered, astral_wire_refresh_profile_tabs, native_pressed, press, profile_owner,
    set_registered, wire_profile_tabs,
};

use astral_wire::properties::current;

const ROW: i32 = 10;
const TAB: i32 = 11;
const TEXT: i32 = 12;
const INDICATOR: i32 = 13;
const PAGES_PARENT: i32 = 20;
const PAGES: i32 = 21;
const SCROLL_PARENT: i32 = 30;
const SCROLL: i32 = 31;

fn bytes_of(out: Out) -> Vec<u8> {
    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();

    bytes
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn profile_batch() -> Vec<u8> {
    batch_named(b"profile-tab-pages", b"profile-scroll")
}

fn batch_named(pages: &[u8], scroll: &[u8]) -> Vec<u8> {
    let properties = current();
    let mut out = Out::batch();
    out.create(ROW, b"view", 0);
    out.create(TAB, b"view", 3);
    out.prop_string(properties.role, b"tab");
    out.prop_string(properties.accessibility_label, b"Main");
    out.prop_bool(properties.accessibility_selected, true);
    out.create(TEXT, b"text", 2);
    out.prop_string(properties.text, b"Main");
    out.prop_long(properties.color, 0xFFFB_FBFB);
    out.create(INDICATOR, b"stack", 0);
    out.create(PAGES_PARENT, b"view", 0);
    out.create(PAGES, b"hscroll", 1);
    out.prop_string(properties.accessibility_id, pages);
    out.put_children(TAB, &[TEXT]);
    out.put_children(ROW, &[TAB, INDICATOR]);
    out.create(SCROLL_PARENT, b"view", 0);
    out.create(SCROLL, b"scroll", 1);
    out.prop_string(properties.accessibility_id, scroll);
    out.put_children(PAGES_PARENT, &[PAGES]);
    out.put_children(SCROLL_PARENT, &[SCROLL]);

    bytes_of(out)
}

fn rewritten(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    let mut out = Out::default();
    let mut changed: c_int = 0;

    unsafe {
        wire_profile_tabs(
            bytes.as_ptr(),
            spans.as_ptr(),
            count,
            &mut out,
            &mut changed,
            bytes.len(),
        )
    };

    let result = (changed != 0)
        .then(|| unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec());
    out.discard();

    result
}

fn refreshed() -> Option<Vec<u8>> {
    let mut buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    if unsafe { astral_wire_refresh_profile_tabs(&mut buffer) } == 0 {
        return None;
    }

    let bytes = unsafe { core::slice::from_raw_parts(buffer.bytes, buffer.length) }.to_vec();
    unsafe { astral_wire::rewrite::astral_wire_buffer_free(&mut buffer) };

    Some(bytes)
}

#[test]
fn adds_a_registered_tab_and_swaps_the_pages_when_it_is_pressed() {
    set_registered(vec![Registered {
        identifier: 900,
        label: "Demo".into(),
        footer: false,
    }]);
    let _ = refreshed();
    let output = rewritten(&profile_batch()).expect("the profile batch gains a tab");
    assert!(contains(&output, b"astral.profile-tab.900"));
    assert!(contains(&output, b"Demo"));
    assert!(refreshed().is_none());
    assert!(!press("astral.profile-tab.901"));
    assert!(press("astral.profile-tab.900"));
    let selected = refreshed().expect("selecting the tab redraws the profile");
    assert!(contains(&selected, &PAGES.to_le_bytes()));
    assert!(native_pressed(TAB));
    assert!(refreshed().is_some());
    assert!(!native_pressed(TAB));
    replays_and_reloads_do_not_duplicate_tabs();
    pins_a_footer_below_the_profile_scroll();
    adds_the_tab_to_the_own_profile_sheet();
}

fn adds_the_tab_to_the_own_profile_sheet() {
    let mut removed = Out::batch();
    removed.remove(&[ROW, PAGES_PARENT, SCROLL_PARENT]);
    let _ = rewritten(&bytes_of(removed));
    set_registered(vec![Registered {
        identifier: 960,
        label: "Reviews".into(),
        footer: true,
    }]);
    let _ = refreshed();
    note_profile_request("GET", "/api/v9/users/222/profile");
    set_own_user(111);
    let output = rewritten(&batch_named(b"you-tab-pages", b"you-scroll"))
        .expect("the own profile sheet gains a tab");
    assert!(contains(&output, b"astral.profile-tab.960"));
    assert!(!contains(&output, b"astral.profile-footer.960"));
    assert_eq!(profile_owner(b"you-tab-pages"), Some(111));
    assert_eq!(profile_owner(b"profile-tab-pages"), Some(222));
    assert_eq!(profile_owner(b"gallery-pages"), None);
}

fn pins_a_footer_below_the_profile_scroll() {
    let mut removed = Out::batch();
    removed.remove(&[ROW, PAGES_PARENT, SCROLL_PARENT]);
    let _ = rewritten(&bytes_of(removed));
    set_registered(vec![Registered {
        identifier: 950,
        label: "Reviews".into(),
        footer: true,
    }]);
    let _ = refreshed();
    let output = rewritten(&profile_batch()).expect("the profile batch gains a footer");
    assert!(contains(&output, b"astral.profile-footer.950"));
    assert_eq!(child_count(&output, SCROLL_PARENT), 2);
    assert!(press("astral.profile-tab.950"));
    assert!(refreshed().is_some());
    set_registered(Vec::new());
    assert_eq!(
        child_count(&refreshed().expect("remove the footer"), SCROLL_PARENT),
        1
    );
}

fn child_count(bytes: &[u8], id: i32) -> u32 {
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    spans[..count]
        .iter()
        .rev()
        .find(|span| span.id == id && span.op == astral_wire::tag::Op::SetChildren)
        .expect("tab row")
        .child_count
}

fn replays_and_reloads_do_not_duplicate_tabs() {
    let mut removed = Out::batch();
    removed.remove(&[ROW, PAGES_PARENT]);
    let _ = rewritten(&bytes_of(removed));
    set_registered(vec![Registered {
        identifier: 901,
        label: "Reviews".into(),
        footer: false,
    }]);
    let _ = refreshed();
    let mut output = rewritten(&profile_batch()).expect("initial profile tab");

    let cached = output.clone();

    for identifier in 902..912 {
        output = rewritten(&output).unwrap_or(output);
        assert_eq!(child_count(&output, ROW), 3);
        set_registered(vec![Registered {
            identifier,
            label: "Reviews".into(),
            footer: false,
        }]);
        let reload = refreshed().expect("reload profile tab");
        output = rewritten(&reload).unwrap_or(reload);
        assert_eq!(child_count(&output, ROW), 3);
        let replayed = rewritten(&cached).unwrap_or_else(|| cached.clone());
        assert_eq!(child_count(&replayed, ROW), 3);
        assert_eq!(child_count(&replayed, PAGES_PARENT), 2);
    }

    set_registered(Vec::new());
    assert_eq!(
        child_count(&refreshed().expect("remove profile tab"), ROW),
        2
    );
}
