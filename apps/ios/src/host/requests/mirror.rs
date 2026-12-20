use core::ffi::c_void;
use core::ptr;
use core::time::Duration;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use objc2::msg_send;
use objc2::runtime::Bool;
use objc2_core_foundation::CGRect;

use super::main_thread::main_after;

type Pointer = *mut c_void;
type OutputCallback = extern "C" fn(Pointer, Pointer, i32, u32, Pointer);

const CODEC_H264: u32 = u32::from_be_bytes(*b"avc1");
const PIXEL_FORMAT_BGRA: u32 = u32::from_be_bytes(*b"BGRA");
const BITMAP_INFO_BGRA: u32 = 2 | (2 << 12);
const NUMBER_SINT32: isize = 3;
const MICROSECONDS: i32 = 1_000_000;
const TIME_VALID: u32 = 1;
const KEYFRAME_SECONDS: i32 = 2;
const BITS_PER_COMPONENT: usize = 8;

#[repr(C)]
#[derive(Clone, Copy)]
struct CMTime {
    value: i64,
    timescale: i32,
    flags: u32,
    epoch: i64,
}

const INVALID_TIME: CMTime = CMTime {
    value: 0,
    timescale: 0,
    flags: 0,
    epoch: 0,
};

#[link(name = "VideoToolbox", kind = "framework")]
unsafe extern "C" {
    static kVTCompressionPropertyKey_RealTime: Pointer;
    static kVTCompressionPropertyKey_ProfileLevel: Pointer;
    static kVTCompressionPropertyKey_AverageBitRate: Pointer;
    static kVTCompressionPropertyKey_MaxKeyFrameInterval: Pointer;
    static kVTCompressionPropertyKey_AllowFrameReordering: Pointer;
    static kVTProfileLevel_H264_Baseline_AutoLevel: Pointer;

    fn VTCompressionSessionCreate(
        allocator: Pointer,
        width: i32,
        height: i32,
        codec: u32,
        specification: Pointer,
        source_attributes: Pointer,
        compressed_allocator: Pointer,
        callback: Option<OutputCallback>,
        refcon: Pointer,
        session: *mut Pointer,
    ) -> i32;
    fn VTSessionSetProperty(session: Pointer, key: Pointer, value: Pointer) -> i32;
    fn VTCompressionSessionPrepareToEncodeFrames(session: Pointer) -> i32;
    fn VTCompressionSessionEncodeFrame(
        session: Pointer,
        image: Pointer,
        presentation: CMTime,
        duration: CMTime,
        properties: Pointer,
        source: Pointer,
        flags: *mut u32,
    ) -> i32;
    fn VTCompressionSessionInvalidate(session: Pointer);
}

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    static kCMSampleAttachmentKey_NotSync: Pointer;

    fn CMSampleBufferGetDataBuffer(sample: Pointer) -> Pointer;
    fn CMBlockBufferGetDataLength(block: Pointer) -> usize;
    fn CMBlockBufferCopyDataBytes(
        block: Pointer,
        offset: usize,
        length: usize,
        destination: Pointer,
    ) -> i32;
    fn CMSampleBufferGetFormatDescription(sample: Pointer) -> Pointer;
    fn CMSampleBufferGetPresentationTimeStamp(sample: Pointer) -> CMTime;
    fn CMSampleBufferGetSampleAttachmentsArray(sample: Pointer, create: bool) -> Pointer;
    fn CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
        description: Pointer,
        index: usize,
        set: *mut *const u8,
        size: *mut usize,
        count: *mut usize,
        header_length: *mut i32,
    ) -> i32;
}

#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    fn CVPixelBufferCreate(
        allocator: Pointer,
        width: usize,
        height: usize,
        format: u32,
        attributes: Pointer,
        buffer: *mut Pointer,
    ) -> i32;
    fn CVPixelBufferLockBaseAddress(buffer: Pointer, flags: u64) -> i32;
    fn CVPixelBufferUnlockBaseAddress(buffer: Pointer, flags: u64) -> i32;
    fn CVPixelBufferGetBaseAddress(buffer: Pointer) -> Pointer;
    fn CVPixelBufferGetBytesPerRow(buffer: Pointer) -> usize;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGColorSpaceCreateDeviceRGB() -> Pointer;
    fn CGColorSpaceRelease(space: Pointer);
    fn CGBitmapContextCreate(
        data: Pointer,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        space: Pointer,
        info: u32,
    ) -> Pointer;
    fn CGContextRelease(context: Pointer);
    fn CGContextTranslateCTM(context: Pointer, x: f64, y: f64);
    fn CGContextScaleCTM(context: Pointer, x: f64, y: f64);
}

#[link(name = "UIKit", kind = "framework")]
unsafe extern "C" {
    fn UIGraphicsPushContext(context: Pointer);
    fn UIGraphicsPopContext();
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFBooleanTrue: Pointer;
    static kCFBooleanFalse: Pointer;

    fn CFNumberCreate(allocator: Pointer, kind: isize, value: *const c_void) -> Pointer;
    fn CFRelease(object: *const c_void);
    fn CFArrayGetCount(array: Pointer) -> isize;
    fn CFArrayGetValueAtIndex(array: Pointer, index: isize) -> Pointer;
    fn CFDictionaryContainsKey(dictionary: Pointer, key: Pointer) -> bool;
}

struct Session {
    compression: Pointer,
    pixels: Pointer,
    width: u32,
    height: u32,
    interval: Duration,
}

unsafe impl Send for Session {}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(0);
static SIZE: AtomicU64 = AtomicU64::new(0);

fn session() -> std::sync::MutexGuard<'static, Option<Session>> {
    SESSION
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn number(value: i32) -> Pointer {
    unsafe { CFNumberCreate(ptr::null_mut(), NUMBER_SINT32, ptr::from_ref(&value).cast()) }
}

fn set_number(compression: Pointer, key: Pointer, value: i32) {
    let value = number(value);

    unsafe {
        VTSessionSetProperty(compression, key, value);
        CFRelease(value);
    }
}

fn parameter_set(description: Pointer, index: usize) -> Option<Vec<u8>> {
    let mut set = ptr::null();
    let mut size = 0;

    let status = unsafe {
        CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
            description,
            index,
            &raw mut set,
            &raw mut size,
            ptr::null_mut(),
            ptr::null_mut(),
        )
    };

    (status == 0 && !set.is_null())
        .then(|| unsafe { core::slice::from_raw_parts(set, size) }.to_vec())
}

fn is_key(sample: Pointer) -> bool {
    let attachments = unsafe { CMSampleBufferGetSampleAttachmentsArray(sample, false) };

    if attachments.is_null() || unsafe { CFArrayGetCount(attachments) } == 0 {
        return true;
    }

    let first = unsafe { CFArrayGetValueAtIndex(attachments, 0) };

    !unsafe { CFDictionaryContainsKey(first, kCMSampleAttachmentKey_NotSync) }
}

extern "C" fn encoded(_: Pointer, _: Pointer, status: i32, _: u32, sample: Pointer) {
    if status != 0 || sample.is_null() {
        return;
    }

    let key = is_key(sample);
    let size = SIZE.load(Ordering::Relaxed);
    let (width, height) = ((size >> 16) as u16, size as u16);

    if key {
        let description = unsafe { CMSampleBufferGetFormatDescription(sample) };

        if let (Some(sps), Some(pps)) =
            (parameter_set(description, 0), parameter_set(description, 1))
        {
            astral_core::app::dev_mirror::set_parameters(&sps, &pps, width, height);
        }
    }

    let block = unsafe { CMSampleBufferGetDataBuffer(sample) };
    let length = unsafe { CMBlockBufferGetDataLength(block) };
    let mut data = vec![0u8; length];

    if unsafe { CMBlockBufferCopyDataBytes(block, 0, length, data.as_mut_ptr().cast()) } != 0 {
        return;
    }

    let time = unsafe { CMSampleBufferGetPresentationTimeStamp(sample) };

    let microseconds = if time.timescale > 0 {
        (i128::from(time.value) * i128::from(MICROSECONDS) / i128::from(time.timescale)) as u64
    } else {
        0
    };

    astral_core::app::dev_mirror::push_sample(&data, key, microseconds);
}

fn window_size() -> Option<(f64, f64)> {
    let window = crate::phoenix::image::window()?;
    let bounds: CGRect = unsafe { msg_send![&*window, bounds] };

    Some((bounds.size.width, bounds.size.height))
}

fn window_pixels() -> Option<(f64, f64)> {
    let window = crate::phoenix::image::window()?;
    let bounds: CGRect = unsafe { msg_send![&*window, bounds] };

    let screen: Option<objc2::rc::Retained<objc2::runtime::AnyObject>> =
        unsafe { msg_send![&*window, screen] };

    let scale: f64 = screen.map_or(1.0, |screen| unsafe { msg_send![&*screen, scale] });

    Some((bounds.size.width * scale, bounds.size.height * scale))
}

fn create(
    width: u32,
    height: u32,
    frames_per_second: u32,
    bits_per_second: u32,
) -> Option<Session> {
    let mut compression = ptr::null_mut();

    let status = unsafe {
        VTCompressionSessionCreate(
            ptr::null_mut(),
            width as i32,
            height as i32,
            CODEC_H264,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            Some(encoded),
            ptr::null_mut(),
            &raw mut compression,
        )
    };

    if status != 0 || compression.is_null() {
        return None;
    }

    unsafe {
        VTSessionSetProperty(
            compression,
            kVTCompressionPropertyKey_RealTime,
            kCFBooleanTrue,
        );
        VTSessionSetProperty(
            compression,
            kVTCompressionPropertyKey_ProfileLevel,
            kVTProfileLevel_H264_Baseline_AutoLevel,
        );
        VTSessionSetProperty(
            compression,
            kVTCompressionPropertyKey_AllowFrameReordering,
            kCFBooleanFalse,
        );
    }

    set_number(
        compression,
        unsafe { kVTCompressionPropertyKey_AverageBitRate },
        bits_per_second as i32,
    );
    set_number(
        compression,
        unsafe { kVTCompressionPropertyKey_MaxKeyFrameInterval },
        frames_per_second as i32 * KEYFRAME_SECONDS,
    );
    unsafe { VTCompressionSessionPrepareToEncodeFrames(compression) };

    let mut pixels = ptr::null_mut();

    let created = unsafe {
        CVPixelBufferCreate(
            ptr::null_mut(),
            width as usize,
            height as usize,
            PIXEL_FORMAT_BGRA,
            ptr::null_mut(),
            &raw mut pixels,
        )
    };

    if created != 0 || pixels.is_null() {
        unsafe {
            VTCompressionSessionInvalidate(compression);
            CFRelease(compression);
        }

        return None;
    }

    Some(Session {
        compression,
        pixels,
        width,
        height,
        interval: Duration::from_secs(1) / frames_per_second.max(1),
    })
}

fn draw(session: &Session, points: (f64, f64)) -> bool {
    let Some(window) = crate::phoenix::image::window() else {
        return false;
    };

    let bounds: CGRect = unsafe { msg_send![&*window, bounds] };

    unsafe { CVPixelBufferLockBaseAddress(session.pixels, 0) };
    let space = unsafe { CGColorSpaceCreateDeviceRGB() };

    let context = unsafe {
        CGBitmapContextCreate(
            CVPixelBufferGetBaseAddress(session.pixels),
            session.width as usize,
            session.height as usize,
            BITS_PER_COMPONENT,
            CVPixelBufferGetBytesPerRow(session.pixels),
            space,
            BITMAP_INFO_BGRA,
        )
    };

    let drawn = !context.is_null();

    if drawn {
        unsafe {
            CGContextTranslateCTM(context, 0.0, f64::from(session.height));
            CGContextScaleCTM(
                context,
                f64::from(session.width) / points.0,
                -f64::from(session.height) / points.1,
            );
            UIGraphicsPushContext(context);
            let _: Bool =
                msg_send![&*window, drawViewHierarchyInRect: bounds, afterScreenUpdates: Bool::NO];
            UIGraphicsPopContext();
            CGContextRelease(context);
        }
    }

    unsafe {
        CGColorSpaceRelease(space);
        CVPixelBufferUnlockBaseAddress(session.pixels, 0);
    }

    drawn
}

fn frame(generation: u64, started: std::time::Instant) {
    if GENERATION.load(Ordering::SeqCst) != generation {
        return;
    }

    let Some(points) = window_size() else {
        return;
    };

    let interval = {
        let guard = session();

        let Some(session) = guard.as_ref() else {
            return;
        };

        if draw(session, points) {
            let time = CMTime {
                value: started.elapsed().as_micros() as i64,
                timescale: MICROSECONDS,
                flags: TIME_VALID,
                epoch: 0,
            };

            unsafe {
                VTCompressionSessionEncodeFrame(
                    session.compression,
                    session.pixels,
                    time,
                    INVALID_TIME,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                );
            }
        }

        session.interval
    };

    main_after(interval, move || frame(generation, started));
}

pub(super) fn start(frames_per_second: u32, bits_per_second: u32, longest_side: u32) -> bool {
    stop();

    let Some((width, height)) = super::main_thread::on_main_within(window_pixels).flatten() else {
        return false;
    };

    let (width, height) =
        astral_core::app::dev_mirror::scaled_size_within(width as u32, height as u32, longest_side);

    let Some(created) = create(width, height, frames_per_second, bits_per_second) else {
        return false;
    };

    SIZE.store(
        u64::from(width) << 16 | u64::from(height),
        Ordering::Relaxed,
    );
    *session() = Some(created);
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let started = std::time::Instant::now();
    super::main_thread::main_async(move || frame(generation, started));

    true
}

pub(super) fn stop() {
    GENERATION.fetch_add(1, Ordering::SeqCst);

    if let Some(old) = session().take() {
        unsafe {
            VTCompressionSessionInvalidate(old.compression);
            CFRelease(old.compression);
            CFRelease(old.pixels);
        }
    }
}
