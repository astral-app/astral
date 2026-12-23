use std::collections::BTreeSet;

use astral_tools::studio_lessons::lessons;

#[test]
fn every_lesson_reads_and_each_step_can_be_checked() {
    let lessons = lessons().expect("lessons");
    let names: BTreeSet<&str> = lessons.iter().map(|lesson| lesson.id.as_str()).collect();

    assert!(!lessons.is_empty());
    assert_eq!(names.len(), lessons.len(), "every lesson has its own id");

    for lesson in &lessons {
        assert!(!lesson.steps.is_empty(), "{} has steps", lesson.id);

        for step in &lesson.steps {
            assert!(
                !step.calls.is_empty() || !step.checks.is_empty(),
                "{}, {} checks something",
                lesson.id,
                step.title
            );
        }
    }
}
