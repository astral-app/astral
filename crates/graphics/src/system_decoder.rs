use core::ffi::c_void;

type CFTypeRef = *const c_void;
type CFIndex = isize;

#[repr(C)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
struct CGSize {
    width: f64,
    height: f64,
}

#[repr(C)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

const NUMBER_SINT64: CFIndex = 4;
const ALPHA_PREMULTIPLIED_LAST: u32 = 1;
const BYTE_ORDER_DEFAULT: u32 = 0;
const OPAQUE: u16 = 255;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFBooleanTrue: CFTypeRef;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
    fn CFDataCreate(allocator: CFTypeRef, bytes: *const u8, length: CFIndex) -> CFTypeRef;
    fn CFNumberCreate(allocator: CFTypeRef, kind: CFIndex, value: *const c_void) -> CFTypeRef;
    fn CFDictionaryCreate(
        allocator: CFTypeRef,
        keys: *const CFTypeRef,
        values: *const CFTypeRef,
        count: CFIndex,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> CFTypeRef;
    fn CFRelease(object: CFTypeRef);
}

#[link(name = "ImageIO", kind = "framework")]
unsafe extern "C" {
    static kCGImageSourceCreateThumbnailFromImageAlways: CFTypeRef;
    static kCGImageSourceCreateThumbnailWithTransform: CFTypeRef;
    static kCGImageSourceThumbnailMaxPixelSize: CFTypeRef;
    static kCGImageSourceShouldCacheImmediately: CFTypeRef;
    fn CGImageSourceCreateWithData(data: CFTypeRef, options: CFTypeRef) -> CFTypeRef;
    fn CGImageSourceGetCount(source: CFTypeRef) -> usize;
    fn CGImageSourceCreateThumbnailAtIndex(
        source: CFTypeRef,
        index: usize,
        options: CFTypeRef,
    ) -> CFTypeRef;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGImageGetWidth(image: CFTypeRef) -> usize;
    fn CGImageGetHeight(image: CFTypeRef) -> usize;
    fn CGColorSpaceCreateDeviceRGB() -> CFTypeRef;
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        space: CFTypeRef,
        bitmap_info: u32,
    ) -> CFTypeRef;
    fn CGContextDrawImage(context: CFTypeRef, rect: CGRect, image: CFTypeRef);
}

struct Owned(CFTypeRef);

impl Owned {
    fn new(object: CFTypeRef) -> Option<Self> {
        (!object.is_null()).then_some(Self(object))
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) };
    }
}

fn thumbnail_options(side: u32) -> Option<Owned> {
    let side = i64::from(side);
    let number = Owned::new(unsafe {
        CFNumberCreate(core::ptr::null(), NUMBER_SINT64, (&raw const side).cast())
    })?;
    let keys = unsafe {
        [
            kCGImageSourceCreateThumbnailFromImageAlways,
            kCGImageSourceCreateThumbnailWithTransform,
            kCGImageSourceShouldCacheImmediately,
            kCGImageSourceThumbnailMaxPixelSize,
        ]
    };
    let values = unsafe { [kCFBooleanTrue, kCFBooleanTrue, kCFBooleanTrue, number.0] };

    Owned::new(unsafe {
        CFDictionaryCreate(
            core::ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            keys.len() as CFIndex,
            &raw const kCFTypeDictionaryKeyCallBacks,
            &raw const kCFTypeDictionaryValueCallBacks,
        )
    })
}

fn unpremultiplied(mut pixels: Vec<u8>) -> Vec<u8> {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);

        if alpha != 0 && alpha != OPAQUE {
            for channel in &mut pixel[..3] {
                *channel = ((u16::from(*channel) * OPAQUE + alpha / 2) / alpha).min(OPAQUE) as u8;
            }
        }
    }

    pixels
}

fn drawn(image: &Owned) -> Option<image::RgbaImage> {
    let width = unsafe { CGImageGetWidth(image.0) };
    let height = unsafe { CGImageGetHeight(image.0) };

    if width == 0 || height == 0 {
        return None;
    }

    let mut pixels = vec![0u8; width.checked_mul(height)?.checked_mul(4)?];
    let space = Owned::new(unsafe { CGColorSpaceCreateDeviceRGB() })?;
    let context = Owned::new(unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            space.0,
            ALPHA_PREMULTIPLIED_LAST | BYTE_ORDER_DEFAULT,
        )
    })?;
    let bounds = CGRect {
        origin: CGPoint { x: 0.0, y: 0.0 },
        size: CGSize {
            width: width as f64,
            height: height as f64,
        },
    };
    unsafe { CGContextDrawImage(context.0, bounds, image.0) };
    drop(context);

    image::RgbaImage::from_raw(
        u32::try_from(width).ok()?,
        u32::try_from(height).ok()?,
        unpremultiplied(pixels),
    )
}

pub fn thumbnail(bytes: &[u8], side: u32) -> Option<image::DynamicImage> {
    let data = Owned::new(unsafe {
        CFDataCreate(
            core::ptr::null(),
            bytes.as_ptr(),
            CFIndex::try_from(bytes.len()).ok()?,
        )
    })?;
    let source = Owned::new(unsafe { CGImageSourceCreateWithData(data.0, core::ptr::null()) })?;

    if unsafe { CGImageSourceGetCount(source.0) } == 0 {
        return None;
    }

    let options = thumbnail_options(side)?;
    let image = Owned::new(unsafe { CGImageSourceCreateThumbnailAtIndex(source.0, 0, options.0) })?;

    drawn(&image).map(image::DynamicImage::ImageRgba8)
}
