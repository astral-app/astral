use core::ffi::c_void;

use astral_core::support::crypto::{hex, sha256};
use block2::RcBlock;
use dispatch2::{DispatchQoS, DispatchQueue, GlobalQueueIdentifier};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_core_foundation::CGFloat;
use objc2_foundation::{NSArray, NSString, NSURL};

use crate::runtime::shared::Sendable;

use super::{
    BROKEN, CACHES_DIRECTORY, CFRelease, CGImageRelease, CGImageSourceCopyPropertiesAtIndex,
    CGImageSourceCreateThumbnailAtIndex, CGImageSourceCreateWithData, CGImageSourceGetCount,
    DEFAULT_DELAY, HTTP_OK, IMAGES, LOADING, MAX_FRAMES, MINIMUM_DELAY,
    NSSearchPathForDirectoriesInDomains, ORIENTATION_UP, OVERLAY_PIXELS, USER_DOMAIN,
    astral_repaint_emoji_composers, kCGImagePropertyGIFDelayTime, kCGImagePropertyGIFDictionary,
    kCGImagePropertyGIFUnclampedDelayTime, kCGImagePropertyWebPDelayTime,
    kCGImagePropertyWebPDictionary, kCGImagePropertyWebPUnclampedDelayTime,
    kCGImageSourceCreateThumbnailFromImageAlways, kCGImageSourceCreateThumbnailWithTransform,
    kCGImageSourceThumbnailMaxPixelSize,
};

fn cache_directory() -> String {
    let paths = unsafe {
        Retained::retain_autoreleased(NSSearchPathForDirectoriesInDomains(
            CACHES_DIRECTORY,
            USER_DOMAIN,
            true,
        ))
    };

    let caches = paths
        .and_then(|paths| paths.firstObject())
        .map(|path| path.to_string())
        .unwrap_or_default();

    format!("{caches}/astral/emoji")
}

fn cache_path(url: &str) -> String {
    let digest = sha256(url.as_bytes());

    format!("{}/{}", cache_directory(), hex(&digest[..16]))
}

fn number(object: Option<Retained<AnyObject>>) -> f64 {
    object.map_or(0.0, |number| unsafe { msg_send![&*number, doubleValue] })
}

fn frame_delay(source: *const c_void, index: usize) -> f64 {
    let properties = unsafe {
        Retained::from_raw(CGImageSourceCopyPropertiesAtIndex(
            source,
            index,
            core::ptr::null(),
        ))
    };

    let Some(properties) = properties else {
        return DEFAULT_DELAY;
    };

    let containers = unsafe {
        [
            (
                kCGImagePropertyWebPDictionary,
                [
                    kCGImagePropertyWebPUnclampedDelayTime,
                    kCGImagePropertyWebPDelayTime,
                ],
            ),
            (
                kCGImagePropertyGIFDictionary,
                [
                    kCGImagePropertyGIFUnclampedDelayTime,
                    kCGImagePropertyGIFDelayTime,
                ],
            ),
        ]
    };

    containers
        .iter()
        .filter_map(|(container, keys)| {
            let frame: Option<Retained<AnyObject>> =
                unsafe { msg_send![&*properties, objectForKey: *container] };

            let frame = frame?;
            keys.iter()
                .map(|key| number(unsafe { msg_send![&*frame, objectForKey: *key] }))
                .find(|delay| *delay > 0.0)
        })
        .find(|delay| *delay > MINIMUM_DELAY)
        .unwrap_or(DEFAULT_DELAY)
}

fn thumbnail_options() -> Retained<AnyObject> {
    let options: Retained<AnyObject> =
        unsafe { msg_send![class!(NSMutableDictionary), dictionary] };

    let yes: Retained<AnyObject> = unsafe { msg_send![class!(NSNumber), numberWithBool: true] };

    let pixels: Retained<AnyObject> =
        unsafe { msg_send![class!(NSNumber), numberWithDouble: OVERLAY_PIXELS] };

    unsafe {
        let _: () = msg_send![&*options, setObject: &*yes, forKey: kCGImageSourceCreateThumbnailFromImageAlways];
        let _: () =
            msg_send![&*options, setObject: &*pixels, forKey: kCGImageSourceThumbnailMaxPixelSize];
        let _: () = msg_send![&*options, setObject: &*yes, forKey: kCGImageSourceCreateThumbnailWithTransform];
    }

    options
}

fn screen_scale() -> CGFloat {
    let screen: Retained<AnyObject> = unsafe { msg_send![class!(UIScreen), mainScreen] };

    unsafe { msg_send![&*screen, scale] }
}

fn decoded_image(data: &AnyObject, scale: CGFloat) -> Option<Retained<AnyObject>> {
    let source = unsafe { CGImageSourceCreateWithData(data, core::ptr::null()) };

    if source.is_null() {
        return None;
    }

    let count = unsafe { CGImageSourceGetCount(source) }.min(MAX_FRAMES);
    let options = thumbnail_options();
    let mut frames: Vec<Retained<AnyObject>> = Vec::new();
    let mut duration = 0.0;

    for index in 0..count {
        let frame = unsafe { CGImageSourceCreateThumbnailAtIndex(source, index, &*options) };

        if frame.is_null() {
            continue;
        }

        let image: Retained<AnyObject> = unsafe {
            msg_send![class!(UIImage), imageWithCGImage: frame.cast_const(), scale: scale, orientation: ORIENTATION_UP]
        };

        frames.push(image);
        unsafe { CGImageRelease(frame) };
        duration += frame_delay(source, index);
    }

    unsafe { CFRelease(source) };

    if frames.len() > 1 {
        let list = NSArray::from_retained_slice(&frames);
        return unsafe {
            msg_send![class!(UIImage), animatedImageWithImages: &*list, duration: duration]
        };
    }

    frames.into_iter().next()
}

fn cached(url: &str) -> Option<Retained<AnyObject>> {
    IMAGES.with_borrow(|images| {
        images
            .as_ref()
            .and_then(|images| unsafe { images.objectForKey(&NSString::from_str(url)) })
    })
}

fn download(url: &str) {
    let Some(link) = NSURL::URLWithString(&NSString::from_str(url)) else {
        return;
    };

    LOADING.with_borrow_mut(|loading| loading.insert(url.to_owned()));
    let address = url.to_owned();
    let handler = RcBlock::new(
        move |body: *mut AnyObject, response: *mut AnyObject, error: *mut AnyObject| {
            let status = unsafe { response.as_ref() }
                .filter(|response| unsafe {
                    msg_send![*response, isKindOfClass: class!(NSHTTPURLResponse)]
                })
                .map_or(0, |response| unsafe { msg_send![response, statusCode] });
            let length: usize =
                unsafe { body.as_ref() }.map_or(0, |body| unsafe { msg_send![body, length] });

            if error.is_null() && status == HTTP_OK && length > 0 {
                let _ = std::fs::create_dir_all(cache_directory());
                let path = NSString::from_str(&cache_path(&address));
                let _: bool = unsafe { msg_send![body, writeToFile: &*path, atomically: true] };
            }

            let address = address.clone();
            DispatchQueue::main().exec_async(move || {
                LOADING.with_borrow_mut(|loading| loading.remove(&address));
                astral_repaint_emoji_composers();
            });
        },
    );
    let session: Retained<AnyObject> = unsafe { msg_send![class!(NSURLSession), sharedSession] };

    let task: Retained<AnyObject> =
        unsafe { msg_send![&*session, dataTaskWithURL: &*link, completionHandler: &*handler] };

    let _: () = unsafe { msg_send![&*task, resume] };
}

enum Decoded {
    Missing,
    Broken,
    Image(Sendable<Retained<AnyObject>>),
}

fn finish_decode(url: String, decoded: Decoded) {
    DispatchQueue::main().exec_async(move || {
        LOADING.with_borrow_mut(|loading| loading.remove(&url));

        let image = match decoded {
            Decoded::Image(image) => image.into_inner(),
            Decoded::Missing => return download(&url),
            Decoded::Broken => {
                BROKEN.with_borrow_mut(|broken| broken.insert(url));
                return;
            }
        };

        IMAGES.with_borrow(|images| {
            if let Some(images) = images {
                unsafe { images.setObject_forKey(&image, &NSString::from_str(&url)) };
            }
        });
        astral_repaint_emoji_composers();
    });
}

fn decode_in_background(url: &str) {
    LOADING.with_borrow_mut(|loading| loading.insert(url.to_owned()));
    let url = url.to_owned();
    let scale = screen_scale();

    DispatchQueue::global_queue(GlobalQueueIdentifier::QualityOfService(
        DispatchQoS::UserInitiated,
    ))
    .exec_async(move || {
        let path = NSString::from_str(&cache_path(&url));

        let data: Option<Retained<AnyObject>> =
            unsafe { msg_send![class!(NSData), dataWithContentsOfFile: &*path] };

        let decoded = match data {
            None => Decoded::Missing,
            Some(data) => decoded_image(&data, scale)
                .map_or(Decoded::Broken, |image| Decoded::Image(Sendable(image))),
        };
        finish_decode(url, decoded);
    });
}

pub(super) fn image_for(url: &str) -> Option<Retained<AnyObject>> {
    if let Some(image) = cached(url) {
        return Some(image);
    }

    let waiting = LOADING.with_borrow(|loading| loading.contains(url))
        || BROKEN.with_borrow(|broken| broken.contains(url));

    if !waiting {
        decode_in_background(url);
    }

    None
}

pub(super) fn codepoints(sequence: &str) -> String {
    sequence
        .chars()
        .map(|character| format!("{:x}", u32::from(character)))
        .collect::<Vec<_>>()
        .join("-")
}
