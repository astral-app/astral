use core::cell::RefCell;
use core::ffi::c_void;
use std::sync::OnceLock;

use block2::RcBlock;
use dispatch2::{DispatchQoS, DispatchQueue, GlobalQueueIdentifier};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::{NSArray, NSData, NSString, NSURL};

use crate::assets::screen_images;
use crate::runtime::shared::{Sendable, Shared};

use super::{
    CFRelease, CGImageRelease, CGImageSourceCopyPropertiesAtIndex, CGImageSourceCreateImageAtIndex,
    CGImageSourceCreateWithData, CGImageSourceGetCount, LARGE_IMAGE_BYTES, MAXIMUM_FRAMES,
    MINIMUM_FRAME_DELAY, kCGImagePropertyGIFDelayTime, kCGImagePropertyGIFDictionary,
    kCGImagePropertyGIFUnclampedDelayTime, ns,
};

fn images() -> &'static AnyObject {
    static IMAGES: OnceLock<Shared<AnyObject>> = OnceLock::new();

    IMAGES
        .get_or_init(|| Shared(unsafe { msg_send![class!(NSCache), new] }))
        .get()
}

pub(super) fn cached_image(address: &str) -> Option<Retained<AnyObject>> {
    unsafe { msg_send![images(), objectForKey: &*NSString::from_str(address)] }
}

fn frame_delay(source: *const c_void, index: usize) -> f64 {
    let properties = unsafe {
        Retained::from_raw(CGImageSourceCopyPropertiesAtIndex(
            source,
            index,
            core::ptr::null(),
        ))
    };

    let gif: Option<Retained<AnyObject>> = properties.and_then(|properties| unsafe {
        msg_send![&*properties, objectForKey: kCGImagePropertyGIFDictionary]
    });
    let delay: Option<Retained<AnyObject>> = gif.and_then(|gif| {
        let unclamped: Option<Retained<AnyObject>> =
            unsafe { msg_send![&*gif, objectForKey: kCGImagePropertyGIFUnclampedDelayTime] };

        unclamped
            .or_else(|| unsafe { msg_send![&*gif, objectForKey: kCGImagePropertyGIFDelayTime] })
    });
    let seconds: f64 = delay.map_or(0.0, |delay| unsafe { msg_send![&*delay, doubleValue] });

    seconds.max(MINIMUM_FRAME_DELAY)
}

fn still_image(data: &NSData) -> Option<Retained<AnyObject>> {
    screen_images::decode_for_screen(data)
}

fn preview_image(data: &NSData) -> Option<Retained<AnyObject>> {
    if data.length() > LARGE_IMAGE_BYTES {
        return still_image(data);
    }

    let source =
        unsafe { CGImageSourceCreateWithData(core::ptr::from_ref(data).cast(), core::ptr::null()) };

    if source.is_null() {
        return still_image(data);
    }

    let count = unsafe { CGImageSourceGetCount(source) };

    if !(2..=MAXIMUM_FRAMES).contains(&count) {
        unsafe { CFRelease(source) };
        return still_image(data);
    }

    let mut frames: Vec<Retained<AnyObject>> = Vec::with_capacity(count);
    let mut duration = 0.0;

    for index in 0..count {
        let frame = unsafe { CGImageSourceCreateImageAtIndex(source, index, core::ptr::null()) };

        if frame.is_null() {
            continue;
        }

        frames.push(unsafe { msg_send![class!(UIImage), imageWithCGImage: frame.cast_const()] });
        unsafe { CGImageRelease(frame) };
        duration += frame_delay(source, index);
    }

    unsafe { CFRelease(source) };

    if frames.len() < 2 {
        return still_image(data);
    }

    let list = NSArray::from_retained_slice(&frames);

    let animated: Option<Retained<AnyObject>> =
        unsafe { msg_send![class!(UIImage), animatedImageWithImages: &*list, duration: duration] };

    animated.or_else(|| frames.into_iter().next())
}

pub(super) fn load_image(address: &str, completion: impl Fn(&AnyObject) + 'static) {
    if let Some(cached) = cached_image(address) {
        completion(&cached);
        return;
    }

    if !address.starts_with("https://") {
        return;
    }

    let Some(url) = NSURL::URLWithString(&ns(address)) else {
        return;
    };

    let address = address.to_owned();
    let address_key = address.clone();
    let job = Sendable((url, completion));
    DispatchQueue::global_queue(GlobalQueueIdentifier::QualityOfService(
        DispatchQoS::UserInitiated,
    ))
    .exec_async(move || {
        let (url, completion) = job.into_inner();
        let completion = Sendable(completion);

        let deliver = move |data: Option<Retained<NSData>>| {
            let Some(image) = data.as_deref().and_then(preview_image) else {
                return;
            };

            let _: () = unsafe { msg_send![images(), setObject: &*image, forKey: &*ns(&address)] };
            let job = Sendable((image, completion));
            DispatchQueue::main().exec_async(move || {
                let (image, completion) = job.into_inner();
                (completion.into_inner())(&image);
            });
        };

        if let Some(bytes) = astral_core::support::image_cache::read(&address_key) {
            deliver(Some(NSData::with_bytes(&bytes)));
            return;
        }

        let deliver = Sendable(RefCell::new(Some(deliver)));
        let handler = RcBlock::new(
            move |data: *mut NSData, _response: *mut AnyObject, _error: *mut AnyObject| {
                if let Some(deliver) = deliver.0.borrow_mut().take() {
                    deliver(unsafe { Retained::retain(data) });
                }
            },
        );

        let session: Retained<AnyObject> =
            unsafe { msg_send![class!(NSURLSession), sharedSession] };

        let task: Retained<AnyObject> =
            unsafe { msg_send![&*session, dataTaskWithURL: &*url, completionHandler: &*handler] };

        let _: () = unsafe { msg_send![&*task, resume] };
    });
}
