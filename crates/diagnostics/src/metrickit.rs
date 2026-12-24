use core::ffi::{c_char, c_int};
use std::sync::RwLock;

use serde_json::Value;

const MAX_FRAMES: usize = 60;
const SIGNATURE_FRAMES: usize = 8;

pub type ImageCheck = unsafe fn(*const c_char, usize) -> c_int;

static IMAGE_CHECK: RwLock<Option<ImageCheck>> = RwLock::new(None);
static APP_IMAGES: RwLock<Option<AppImages>> = RwLock::new(None);

pub struct AppImages {
    pub loaded: std::collections::BTreeSet<String>,
    pub executable: String,
    pub frameworks: String,
}

impl AppImages {
    fn contains(&self, binary: &str) -> bool {
        let frameworks = std::path::Path::new(&self.frameworks);

        self.loaded.contains(binary)
            || binary == self.executable
            || frameworks.join(format!("{binary}.framework")).exists()
            || frameworks.join(binary).exists()
    }
}

pub fn set_app_images(images: AppImages) {
    *APP_IMAGES
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(images);
}

fn unsigned_member(object: &Value, key: &str) -> u64 {
    match object.get(key) {
        Some(value) => value
            .as_u64()
            .or_else(|| value.as_i64().map(|signed| signed as u64))
            .unwrap_or(0),
        None => 0,
    }
}

fn text_member(object: &Value, key: &str) -> String {
    match object.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
        None => String::new(),
    }
}

fn crashing_thread(diagnostic: &Value) -> Option<&Value> {
    let stacks = diagnostic
        .get("callStackTree")?
        .get("callStacks")?
        .as_array()?;

    stacks
        .iter()
        .find(|stack| stack.get("threadAttributed").and_then(Value::as_bool) == Some(true))
        .or_else(|| stacks.first())
}

fn from_this_app(frame: &Value) -> bool {
    let binary = text_member(frame, "binaryName");

    if binary.is_empty() {
        return true;
    }

    if let Some(images) = APP_IMAGES
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .as_ref()
    {
        return images.contains(&binary);
    }

    let Some(check) = *IMAGE_CHECK
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
    else {
        return true;
    };

    unsafe { check(binary.as_ptr().cast(), binary.len()) != 0 }
}

fn frame_line(index: usize, frame: &Value) -> String {
    let mut line = format!("#{index} {:#x}", unsigned_member(frame, "address"));
    let binary = text_member(frame, "binaryName");

    if !binary.is_empty() {
        line.push_str(&format!(
            " {binary} + {:#x}",
            unsigned_member(frame, "offsetIntoBinaryTextSegment")
        ));
    }

    let uuid = text_member(frame, "binaryUUID");

    if !uuid.is_empty() {
        line.push_str(&format!(" UUID {uuid}"));
    }

    line.push('\n');

    line
}

fn attributed_frames(diagnostic: &Value) -> Option<Vec<&Value>> {
    let thread = diagnostic
        .is_object()
        .then(|| crashing_thread(diagnostic))
        .flatten()?;
    let mut frame = thread.get("callStackRootFrames")?.as_array()?.first();
    let mut frames = Vec::new();

    while let Some(current) =
        frame.filter(|current| current.is_object() && frames.len() < MAX_FRAMES)
    {
        if !from_this_app(current) {
            return None;
        }

        frames.push(current);
        frame = current
            .get("subFrames")
            .and_then(Value::as_array)
            .and_then(|children| children.first());
    }

    Some(frames)
}

fn stack_text(diagnostic: &Value) -> Option<String> {
    let frames = attributed_frames(diagnostic)?;

    Some(
        frames
            .iter()
            .enumerate()
            .map(|(index, frame)| frame_line(index, frame))
            .collect(),
    )
}

fn in_system_library(binary: &str) -> bool {
    binary.starts_with("lib") && binary.ends_with(".dylib")
}

fn stable_frame(frame: &Value) -> Option<String> {
    let binary = text_member(frame, "binaryName");

    (!binary.is_empty()).then(|| {
        format!(
            "{binary} + {:#x} UUID {}",
            unsigned_member(frame, "offsetIntoBinaryTextSegment"),
            text_member(frame, "binaryUUID")
        )
    })
}

/// What stays the same each time one crash happens: its signal and where the topmost frames sit in their binaries,
/// never the load addresses, the device or the iOS version. `crash-issues.yml` finds older issues the same way.
pub fn signature(diagnostic: &Value) -> Option<String> {
    let frames = attributed_frames(diagnostic)?;
    let own = |frame: &Value| !in_system_library(&text_member(frame, "binaryName"));

    let any_own = frames.iter().any(|frame| own(frame));
    let shown: Vec<String> = frames
        .iter()
        .filter(|frame| !any_own || own(frame))
        .filter_map(|frame| stable_frame(frame))
        .take(SIGNATURE_FRAMES)
        .collect();

    (!shown.is_empty()).then(|| {
        format!(
            "Signal {}\n{}",
            text_member(&metadata(diagnostic), "signal"),
            shown.join("\n")
        )
    })
}

fn metadata(diagnostic: &Value) -> Value {
    diagnostic
        .get("diagnosticMetaData")
        .cloned()
        .unwrap_or_else(|| Value::Object(Default::default()))
}

pub fn crash_stack(crash: &Value) -> Option<String> {
    let frames = stack_text(crash)?;
    let metadata = metadata(crash);
    let mut text = format!("Signal {}\n", text_member(&metadata, "signal"));
    let exception = text_member(&metadata, "exceptionType");

    if !exception.is_empty() {
        text.push_str(&format!(
            "Exception {exception} code {}\n",
            text_member(&metadata, "exceptionCode")
        ));
    }

    let reason = text_member(&metadata, "terminationReason");

    if !reason.is_empty() {
        text.push_str(&format!("Termination {reason}\n"));
    }

    for key in [
        "appVersion",
        "appBuildVersion",
        "osVersion",
        "deviceType",
        "platformArchitecture",
    ] {
        let value = text_member(&metadata, key);

        if !value.is_empty() {
            text.push_str(&format!("{key}: {value}\n"));
        }
    }

    Some(text + &frames)
}

pub fn hang_stack(hang: &Value) -> Option<String> {
    let frames = stack_text(hang)?;

    Some(format!(
        "Hang {}\n{frames}",
        text_member(&metadata(hang), "hangDuration")
    ))
}

pub fn disk_write_stack(disk_write: &Value) -> Option<String> {
    let frames = stack_text(disk_write)?;

    Some(format!(
        "Disk writes {}\n{frames}",
        text_member(&metadata(disk_write), "writesCaused")
    ))
}
