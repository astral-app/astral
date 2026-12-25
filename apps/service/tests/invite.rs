use astral_service::invite::{INVITE_CACHE_SECONDS, INVITE_MAX_AGE_SECONDS, invite_request};

#[test]
fn the_remembered_invite_is_a_new_one_that_outlives_the_cache() {
    let request = invite_request();

    assert_eq!(request["unique"], true);
    assert_eq!(request["max_age"], INVITE_MAX_AGE_SECONDS);
    const { assert!(INVITE_MAX_AGE_SECONDS > INVITE_CACHE_SECONDS) };
}
