use core::ffi::c_void;
use std::sync::OnceLock;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_core_foundation::{CGFloat, CGRect};
use objc2_foundation::NSString;

use crate::runtime::core_graphics::CGImage;

const ORIENTATION_UP: isize = 0;
const NATURAL_SCALE: CGFloat = 1.0;

unsafe extern "C" {
    static kCGImageSourceCreateThumbnailFromImageAlways: &'static NSString;
    static kCGImageSourceThumbnailMaxPixelSize: &'static NSString;
    static kCGImageSourceCreateThumbnailWithTransform: &'static NSString;
    fn CGImageSourceCreateWithData(
        data: *const AnyObject,
        options: *const AnyObject,
    ) -> *mut c_void;
    fn CGImageSourceCreateThumbnailAtIndex(
        source: *const c_void,
        index: usize,
        options: *const AnyObject,
    ) -> *mut CGImage;
    fn CGImageRelease(image: *mut CGImage);
    fn CFRelease(object: *const c_void);
}

fn screen_pixels() -> CGFloat {
    static PIXELS: OnceLock<CGFloat> = OnceLock::new();

    *PIXELS.get_or_init(|| {
        let screen: Retained<AnyObject> = unsafe { msg_send![class!(UIScreen), mainScreen] };
        let bounds: CGRect = unsafe { msg_send![&*screen, nativeBounds] };

        bounds.size.width.max(bounds.size.height)
    })
}

fn thumbnail_options() -> Retained<AnyObject> {
    let options: Retained<AnyObject> =
        unsafe { msg_send![class!(NSMutableDictionary), dictionary] };
    let yes: Retained<AnyObject> = unsafe { msg_send![class!(NSNumber), numberWithBool: true] };
    let pixels: Retained<AnyObject> =
        unsafe { msg_send![class!(NSNumber), numberWithDouble: screen_pixels()] };

    unsafe {
        let _: () = msg_send![&*options, setObject: &*yes, forKey: kCGImageSourceCreateThumbnailFromImageAlways];
        let _: () =
            msg_send![&*options, setObject: &*pixels, forKey: kCGImageSourceThumbnailMaxPixelSize];
        let _: () = msg_send![&*options, setObject: &*yes, forKey: kCGImageSourceCreateThumbnailWithTransform];
    }

    options
}

fn thumbnail(data: &AnyObject) -> Option<Retained<AnyObject>> {
    let source = unsafe { CGImageSourceCreateWithData(data, core::ptr::null()) };

    if source.is_null() {
        return None;
    }

    let options = thumbnail_options();
    let picture = unsafe { CGImageSourceCreateThumbnailAtIndex(source, 0, &*options) };
    unsafe { CFRelease(source) };

    if picture.is_null() {
        return None;
    }

    let image: Option<Retained<AnyObject>> = unsafe {
        msg_send![class!(UIImage), imageWithCGImage: picture.cast_const(), scale: NATURAL_SCALE, orientation: ORIENTATION_UP]
    };
    unsafe { CGImageRelease(picture) };

    image
}

pub fn decode_for_screen(data: &AnyObject) -> Option<Retained<AnyObject>> {
    thumbnail(data).or_else(|| unsafe { msg_send![class!(UIImage), imageWithData: data] })
}
