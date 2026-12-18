use astral_core::diagnostics::locate::vec_stride;

const LOAD_VEC_FROM_X1: u32 = 0xa940_a428;
const LOAD_VEC_FROM_X9: u32 = 0xa940_a528;
const STEP_X20_BY_112: u32 = 0x9101_c294;
const STEP_X21_BY_48: u32 = 0x9100_c2b5;
const STEP_X20_BY_112_INTO_X21: u32 = 0x9101_c295;
const CALL: u32 = 0x9400_0010;
const RETURN: u32 = 0xd65f_03c0;

#[test]
fn a_loop_over_a_vec_gives_its_element_size() {
    assert_eq!(
        vec_stride(&[LOAD_VEC_FROM_X1, CALL, STEP_X20_BY_112, RETURN]),
        Some(112)
    );
}

#[test]
fn a_loop_not_over_an_argument_vec_gives_nothing() {
    assert_eq!(vec_stride(&[CALL, STEP_X20_BY_112, RETURN]), None);
    assert_eq!(
        vec_stride(&[LOAD_VEC_FROM_X9, CALL, STEP_X20_BY_112, RETURN]),
        None
    );
    assert_eq!(
        vec_stride(&[LOAD_VEC_FROM_X1, STEP_X20_BY_112_INTO_X21, RETURN]),
        None
    );
}

#[test]
fn two_different_steps_give_nothing() {
    assert_eq!(
        vec_stride(&[LOAD_VEC_FROM_X1, STEP_X20_BY_112, STEP_X21_BY_48, RETURN]),
        None
    );
}
