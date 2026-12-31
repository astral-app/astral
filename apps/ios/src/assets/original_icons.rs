use astral_core::plugins::restyled_icons::{self, Picture};
use astral_core::render::convert;

use objc2::msg_send;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2_core_foundation::CGSize;
use objc2_foundation::NSData;

use crate::assets::image_assets::discord_original;

const LARGEST_SIDE: f64 = 512.0;

unsafe extern "C" {
    fn UIImagePNGRepresentation(image: *const AnyObject) -> *mut NSData;
}

fn pixels_wide(points: CGSize) -> Option<u32> {
    let side = points.width.max(points.height) * f64::from(restyled_icons::SCALE);

    (1.0..=LARGEST_SIDE)
        .contains(&side)
        .then(|| side.round() as u32)
}

fn read(name: &str) -> Option<Picture> {
    let image = discord_original(name)?;
    let side = pixels_wide(unsafe { msg_send![&*image, size] })?;
    let png = unsafe { Retained::retain(UIImagePNGRepresentation(Retained::as_ptr(&image))) }?;
    let picture = convert::to_rgba(&png.to_vec(), side)?;

    Some(Picture {
        width: picture.width as usize,
        height: picture.height as usize,
        pixels: picture.data,
    })
}

pub fn install() {
    restyled_icons::set_reader(|name| autoreleasepool(|_| read(name)));
}
