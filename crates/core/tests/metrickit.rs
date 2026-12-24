use astral_core::diagnostics::metrickit::{crash_stack, disk_write_stack, hang_stack, signature};
use serde_json::json;

fn diagnostic(binary: &str) -> serde_json::Value {
    json!({
        "diagnosticMetaData": {
            "signal": "SIGSEGV",
            "exceptionType": 1,
            "exceptionCode": 0,
            "terminationReason": "Namespace SIGNAL",
            "hangDuration": "2 sec",
            "writesCaused": "1 GB"
        },
        "callStackTree": {
            "callStacks": [
                { "callStackRootFrames": [{ "address": 1, "binaryName": "Other" }] },
                {
                    "threadAttributed": true,
                    "callStackRootFrames": [{
                        "address": 4096,
                        "binaryName": binary,
                        "binaryUUID": "807a912d-798a-3702-8889-a57158664190",
                        "offsetIntoBinaryTextSegment": 255,
                        "subFrames": [{ "address": 8192 }]
                    }]
                }
            ]
        }
    })
}

#[test]
fn formats_the_attributed_thread() {
    let text = crash_stack(&diagnostic("Discord")).expect("stack");
    assert_eq!(
        text,
        "Signal SIGSEGV\nException 1 code 0\nTermination Namespace SIGNAL\n#0 0x1000 Discord + 0xff UUID 807a912d-798a-3702-8889-a57158664190\n#1 0x2000\n"
    );
    assert!(
        hang_stack(&diagnostic("Discord"))
            .expect("hang")
            .starts_with("Hang 2 sec\n#0 0x1000")
    );
    assert!(
        disk_write_stack(&diagnostic("Discord"))
            .expect("disk")
            .starts_with("Disk writes 1 GB\n")
    );
}

#[test]
fn rejects_shapes_without_frames() {
    assert!(crash_stack(&json!({})).is_none());
    assert!(crash_stack(&json!({"callStackTree": {"callStacks": []}})).is_none());
}

fn launch(slide: u64, system: &str, offset: u64) -> serde_json::Value {
    json!({
        "diagnosticMetaData": { "signal": 6, "osVersion": system, "deviceType": "iPhone14,6" },
        "callStackTree": { "callStacks": [{ "threadAttributed": true, "callStackRootFrames": [{
            "address": slide + 1,
            "binaryName": "libsystem_kernel.dylib",
            "binaryUUID": system,
            "offsetIntoBinaryTextSegment": 45520,
            "subFrames": [{
                "address": slide + offset,
                "binaryName": "astral.dylib",
                "binaryUUID": "4C4C4405",
                "offsetIntoBinaryTextSegment": offset
            }]
        }] }] }
    })
}

#[test]
fn one_crash_keeps_its_signature_across_launches_devices_and_systems() {
    let first = signature(&launch(0x1_0000_0000, "iPhone OS 27.0", 0x00f5_708c));
    assert_eq!(
        first.as_deref(),
        Some("Signal 6\nastral.dylib + 0xf5708c UUID 4C4C4405")
    );
    assert_eq!(
        first,
        signature(&launch(0x2_0000_0000, "iPhone OS 27.1", 0x00f5_708c))
    );
    assert_ne!(
        first,
        signature(&launch(0x1_0000_0000, "iPhone OS 27.0", 0x00f6_4f58))
    );
}

#[test]
fn a_crash_in_system_libraries_alone_still_has_a_signature() {
    let mut crash = launch(0, "iPhone OS 27.0", 0);
    crash["callStackTree"]["callStacks"][0]["callStackRootFrames"][0]["subFrames"] = json!([]);
    assert_eq!(
        signature(&crash).as_deref(),
        Some("Signal 6\nlibsystem_kernel.dylib + 0xb1d0 UUID iPhone OS 27.0")
    );
}
