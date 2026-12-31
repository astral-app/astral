use astral_tools::yoga_cases::convert;

const UPSTREAM: &str = r#"#include <gtest/gtest.h>

TEST(YogaTest, text_beside_padding) {
  YGConfigRef config = YGConfigNew();
  YGConfigSetErrata(config, YGErrataNone);

  YGNodeRef root = YGNodeNewWithConfig(config);
  YGNodeStyleSetFlexDirection(root, YGFlexDirectionRow);
  YGNodeStyleSetWidthPercent(root, 50);

  YGNodeRef root_child0 = YGNodeNewWithConfig(config);
  YGNodeStyleSetPadding(root_child0, YGEdgeLeft, 2.5);
  YGNodeStyleSetMarginAuto(root_child0, YGEdgeTop);
  YGNodeInsertChild(root, root_child0, 0);
  YGNodeSetContext(root_child0, (void*)"one; (two, three");
  YGNodeSetMeasureFunc(root_child0, &facebook::yoga::test::IntrinsicSizeMeasure);
  YGNodeCalculateLayout(root, YGUndefined, YGUndefined, YGDirectionLTR);

  ASSERT_FLOAT_EQ(0, YGNodeLayoutGetLeft(root));
  ASSERT_FLOAT_EQ(1, YGNodeLayoutGetTop(root));
  ASSERT_FLOAT_EQ(2, YGNodeLayoutGetWidth(root));
  ASSERT_FLOAT_EQ(3, YGNodeLayoutGetHeight(root));

  ASSERT_FLOAT_EQ(-4.5, YGNodeLayoutGetLeft(root_child0));
  ASSERT_FLOAT_EQ(5, YGNodeLayoutGetTop(root_child0));
  ASSERT_FLOAT_EQ(6, YGNodeLayoutGetWidth(root_child0));
  ASSERT_FLOAT_EQ(7, YGNodeLayoutGetHeight(root_child0));

  YGNodeCalculateLayout(root, YGUndefined, YGUndefined, YGDirectionRTL);

  ASSERT_FLOAT_EQ(0, YGNodeLayoutGetLeft(root));
  ASSERT_FLOAT_EQ(1, YGNodeLayoutGetTop(root));
  ASSERT_FLOAT_EQ(2, YGNodeLayoutGetWidth(root));
  ASSERT_FLOAT_EQ(3, YGNodeLayoutGetHeight(root));

  ASSERT_FLOAT_EQ(8, YGNodeLayoutGetLeft(root_child0));
  ASSERT_FLOAT_EQ(5, YGNodeLayoutGetTop(root_child0));
  ASSERT_FLOAT_EQ(6, YGNodeLayoutGetWidth(root_child0));
  ASSERT_FLOAT_EQ(7, YGNodeLayoutGetHeight(root_child0));

  YGNodeFreeRecursive(root);

  YGConfigFree(config);
}
"#;

const TABLE: &str = r#"1 cases, 4 boxes

case text_beside_padding errata=none
flex_direction=row width=50% | 0 1 2 3 | 0 1 2 3
  padding.left=2.5 margin.top=auto text="one; (two, three" | -4.5 5 6 7 | 8 5 6 7
"#;

fn upstream(text: &str) -> [(String, String); 1] {
    [("YGSample.cpp".to_owned(), text.to_owned())]
}

#[test]
fn upstream_yoga_tests_become_rows() {
    let table = convert(&upstream(UPSTREAM)).expect("a table");

    assert_eq!(table.text, TABLE);
    assert_eq!((table.cases, table.boxes, table.grid_cases), (1, 4, 0));
}

#[test]
fn grid_tests_are_counted_and_left_out() {
    let grid = UPSTREAM.replace("YGFlexDirectionRow", "YGDisplayGrid");
    let table = convert(&upstream(&grid)).expect("a table");

    assert_eq!((table.cases, table.grid_cases), (0, 1));
}

#[test]
fn a_call_the_table_cannot_hold_is_named() {
    let unknown = UPSTREAM.replace("YGNodeStyleSetFlexDirection", "YGNodeSetMagic");
    let error = convert(&upstream(&unknown)).err().expect("an error");

    assert!(error.contains("text_beside_padding"), "{error}");
    assert!(error.contains("YGNodeSetMagic"), "{error}");
}
