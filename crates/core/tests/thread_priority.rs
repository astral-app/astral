use astral_core::support::thread_priority::{Priority, lower_current, spawn};

#[test]
fn a_spawned_thread_runs_its_job_and_returns_the_result() {
    let handle = spawn("astral-test", Priority::Background, || 6 * 7).expect("thread starts");

    assert_eq!(handle.join().expect("thread finishes"), 42);
}

#[cfg(any(target_vendor = "apple", target_os = "linux", target_os = "android"))]
#[test]
fn lowering_the_current_thread_succeeds() {
    let lowered = spawn("astral-test", Priority::Utility, || {
        lower_current(Priority::Background)
    })
    .expect("thread starts")
    .join()
    .expect("thread finishes");

    assert!(lowered);
}

#[cfg(target_vendor = "apple")]
#[test]
fn background_threads_report_background_quality_of_service() {
    let class = spawn("astral-test", Priority::Background, || {
        let mut class = libc::qos_class_t::QOS_CLASS_UNSPECIFIED;
        let mut relative = 0;
        unsafe { libc::pthread_get_qos_class_np(libc::pthread_self(), &mut class, &mut relative) };
        class as u32
    })
    .expect("thread starts")
    .join()
    .expect("thread finishes");

    assert_eq!(class, libc::qos_class_t::QOS_CLASS_BACKGROUND as u32);
}
