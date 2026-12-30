use astral_core::diagnostics::freeze_trace::describe;

const TRACE: &str = r#"Subject: Input dispatching timed out
----- Output from /proc/pressure/cpu -----
some avg10=88.92 avg60=49.39 avg300=14.60 total=48372578
----- End output from /proc/pressure/cpu -----

sysTid=12433     state=S    futex_wait_queue_me

----- pid 12433 at 2026-12-30 12:38:10 -----
Cmd line: com.discord

"Signal Catcher" daemon prio=10 tid=6 Runnable
  | group="system" sCount=0
  native: #00 pc 0000000000513478  /apex/com.android.art/lib64/libart.so

"main" prio=5 tid=1 Blocked
  | group="main" sCount=1 ucsCount=0 flags=1
  | sysTid=12433 nice=-10
  at com.discord.Something.run(Something.java:12)
  - waiting to lock <0x0a> (a java.lang.Object) held by thread 31
  at android.os.Handler.handleCallback(Handler.java:958)

"worker" prio=5 tid=31 Native
  | group="main" sCount=1
  native: #00 pc 00000000000b2a5c  /apex/com.android.runtime/lib64/bionic/libc.so (syscall+28)

"astral" prio=5 tid=40 Native
  native: #00 pc 0000000000412345  /data/app/libastral.so (astral_core::app::tick+20)

----- end 12433 -----
"#;

#[test]
fn a_report_keeps_the_main_thread_the_lock_holder_and_astral() {
    let report = describe(TRACE, 8192).expect("the main thread is in the trace");

    assert_eq!(
        report,
        r#"processor pressure: some avg10=88.92 avg60=49.39 avg300=14.60 total=48372578

"main" prio=5 tid=1 Blocked
at com.discord.Something.run(Something.java:12)
- waiting to lock <0x0a> (a java.lang.Object) held by thread 31
at android.os.Handler.handleCallback(Handler.java:958)

"worker" prio=5 tid=31 Native
native: #00 pc 00000000000b2a5c  /apex/com.android.runtime/lib64/bionic/libc.so (syscall+28)

"astral" prio=5 tid=40 Native
native: #00 pc 0000000000412345  /data/app/libastral.so (astral_core::app::tick+20)"#
    );
}

#[test]
fn a_long_main_thread_leaves_room_for_the_others() {
    let long = TRACE.replace(
        "  at android.os.Handler",
        &format!(
            "{}  at android.os.Handler",
            "  at a.b.c(d.java:1)\n".repeat(400)
        ),
    );
    let report = describe(&long, 1024).expect("the main thread is in the trace");

    assert!(report.len() <= 1024);
    assert!(report.contains("\"worker\""));
    assert!(report.contains("libastral.so"));
}

#[test]
fn a_trace_without_threads_has_no_report() {
    assert_eq!(describe("Subject: Input dispatching timed out", 8192), None);
}
