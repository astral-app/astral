use core::time::Duration;
use std::collections::HashMap;
use std::sync::{Mutex, mpsc};

use block2::RcBlock;
use dispatch2::{DispatchQoS, DispatchQueue, GlobalQueueIdentifier};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::{NSArray, NSRange, NSString, NSURL};
use serde_json::{Value, json};

use crate::runtime::shared::Sendable;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(50);
const READ_WRITE: isize = 2;
const AUTHORIZED: isize = 3;
const LIMITED: isize = 4;
const IMAGE: isize = 1;
const VIDEO: isize = 2;
const AUDIO: isize = 3;
const PHOTO_RESOURCE: isize = 1;
const VIDEO_RESOURCE: isize = 2;
const SMART_ALBUM: isize = 2;
const USER_LIBRARY: isize = 209;
const CURRENT_VERSION: isize = 0;
const ORIGINAL_VERSION: isize = 1;
const NOT_FOUND: usize = isize::MAX as usize;
const KEPT_ASSETS: usize = 64;

type KeptAssets = HashMap<String, Sendable<Retained<AnyObject>>>;

static KEPT: Mutex<Option<KeptAssets>> = Mutex::new(None);

fn type_name(kind: isize) -> &'static str {
    match kind {
        IMAGE => "image",
        VIDEO => "video",
        AUDIO => "audio",
        _ => "unknown",
    }
}

fn file_size(asset: &AnyObject) -> i64 {
    let resources: Retained<NSArray<AnyObject>> =
        unsafe { msg_send![class!(PHAssetResource), assetResourcesForAsset: asset] };

    let number = AnyClass::get(c"NSNumber");

    resources
        .iter()
        .filter(|resource| {
            let kind: isize = unsafe { msg_send![&**resource, type] };
            kind == PHOTO_RESOURCE || kind == VIDEO_RESOURCE
        })
        .find_map(|resource| {
            let value: Option<Retained<AnyObject>> =
                unsafe { msg_send![&*resource, valueForKey: &*NSString::from_str("fileSize")] };

            value.filter(|value| {
                number.is_some_and(|number| unsafe { msg_send![&**value, isKindOfClass: number] })
            })
        })
        .map_or(-1, |value| unsafe { msg_send![&*value, longLongValue] })
}

fn library_readable() -> bool {
    let status: isize =
        unsafe { msg_send![class!(PHPhotoLibrary), authorizationStatusForAccessLevel: READ_WRITE] };

    status == AUTHORIZED || status == LIMITED
}

fn entry(asset: &AnyObject) -> Value {
    let duration: f64 = unsafe { msg_send![asset, duration] };
    let kind: isize = unsafe { msg_send![asset, mediaType] };
    let source: Option<Retained<NSString>> = unsafe { msg_send![asset, localIdentifier] };
    let width: usize = unsafe { msg_send![asset, pixelWidth] };
    let height: usize = unsafe { msg_send![asset, pixelHeight] };

    json!({
        "size": file_size(asset),
        "duration": duration,
        "type": type_name(kind),
        "width": width,
        "height": height,
        "source": source.map(|source| source.to_string()).unwrap_or_default(),
    })
}

/// Discord lists the library like the Recents album, which keeps the newest addition last.
fn recents() -> Option<Retained<AnyObject>> {
    let nothing: *mut AnyObject = core::ptr::null_mut();

    let albums: Retained<AnyObject> = unsafe {
        msg_send![class!(PHAssetCollection), fetchAssetCollectionsWithType: SMART_ALBUM, subtype: USER_LIBRARY, options: nothing]
    };

    let album: Option<Retained<AnyObject>> = unsafe { msg_send![&*albums, firstObject] };
    let album = album?;

    Some(unsafe {
        msg_send![class!(PHAsset), fetchAssetsInAssetCollection: &*album, options: nothing]
    })
}

fn fetch_entries(limit: usize) -> Vec<Value> {
    let Some(assets) = recents() else {
        return Vec::new();
    };

    let count: usize = unsafe { msg_send![&*assets, count] };

    (0..count)
        .rev()
        .take(limit)
        .map(|index| {
            let asset: Retained<AnyObject> = unsafe { msg_send![&*assets, objectAtIndex: index] };
            entry(&asset)
        })
        .collect()
}

pub fn astral_fetch_picked_media(limit: usize) {
    let utility = DispatchQueue::global_queue(GlobalQueueIdentifier::QualityOfService(
        DispatchQoS::Utility,
    ));
    utility.exec_async(move || {
        autoreleasepool(|_| {
            let entries = if library_readable() {
                fetch_entries(limit)
            } else {
                Vec::new()
            };

            astral_core::app::picked_media_fetched(&Value::Array(entries).to_string());
        });
    });
}

fn video_asset(identifier: &str) -> Option<Retained<AnyObject>> {
    let identifiers = NSArray::from_retained_slice(&[NSString::from_str(identifier)]);
    let nothing: *mut AnyObject = core::ptr::null_mut();

    let assets: Retained<AnyObject> = unsafe {
        msg_send![class!(PHAsset), fetchAssetsWithLocalIdentifiers: &*identifiers, options: nothing]
    };

    let asset: Option<Retained<AnyObject>> = unsafe { msg_send![&*assets, firstObject] };

    asset.filter(|asset| {
        let kind: isize = unsafe { msg_send![&**asset, mediaType] };
        kind == VIDEO
    })
}

fn local_path(video: Option<&AnyObject>) -> Option<String> {
    let video = video?;
    let url_asset = AnyClass::get(c"AVURLAsset")?;
    let matches: bool = unsafe { msg_send![video, isKindOfClass: url_asset] };

    if !matches {
        return None;
    }

    let url: Retained<NSURL> = unsafe { msg_send![video, URL] };

    if !url.isFileURL() {
        return None;
    }

    url.path().map(|path| path.to_string())
}

fn keep_access(identifier: &str, video: Sendable<Retained<AnyObject>>) {
    let Ok(mut kept) = KEPT.lock() else { return };
    let kept = kept.get_or_insert_default();

    if kept.len() >= KEPT_ASSETS {
        kept.clear();
    }

    kept.insert(identifier.to_owned(), video);
}

fn request_video_file(identifier: &str) -> Option<String> {
    let asset = video_asset(identifier)?;
    let (path, video) = request_version(&asset, CURRENT_VERSION)
        .or_else(|| request_version(&asset, ORIGINAL_VERSION))?;
    keep_access(identifier, video);

    Some(path)
}

fn request_version(
    asset: &AnyObject,
    version: isize,
) -> Option<(String, Sendable<Retained<AnyObject>>)> {
    let options: Retained<AnyObject> = unsafe { msg_send![class!(PHVideoRequestOptions), new] };

    unsafe {
        let _: () = msg_send![&*options, setNetworkAccessAllowed: true];
        let _: () = msg_send![&*options, setVersion: version];
    }

    let (sender, receiver) = mpsc::channel();
    let handler = RcBlock::new(
        move |video: *mut AnyObject, _: *mut AnyObject, _: *mut AnyObject| {
            let video = unsafe { Retained::retain(video) };
            let found = video.and_then(|video| Some((local_path(Some(&video))?, Sendable(video))));
            let _ = sender.send(found);
        },
    );
    let manager: Retained<AnyObject> = unsafe { msg_send![class!(PHImageManager), defaultManager] };

    let _: i32 = unsafe {
        msg_send![&*manager, requestAVAssetForVideo: asset, options: &*options, resultHandler: &*handler]
    };

    receiver.recv_timeout(REQUEST_TIMEOUT).ok().flatten()
}

pub fn astral_find_picked_video(url: &str, source: &str) {
    let (url, source) = (url.to_owned(), source.to_owned());
    let initiated = DispatchQueue::global_queue(GlobalQueueIdentifier::QualityOfService(
        DispatchQoS::UserInitiated,
    ));

    initiated.exec_async(move || {
        let file = autoreleasepool(|_| request_video_file(&source));
        astral_core::app::picked_video_found(&url, file.as_deref());
    });
}

fn absolute(url: &NSURL) -> String {
    url.absoluteString()
        .map(|text| text.to_string())
        .unwrap_or_default()
}

pub fn astral_is_picked_video_url(url: Option<&NSURL>) -> Bool {
    Bool::new(url.is_some_and(|url| astral_core::app::picked_media::is_video_url(&absolute(url))))
}

fn picked_video_path(url: &NSURL) -> Option<String> {
    use astral_core::app::picked_media::{VideoFile, remember_video_file, video_file};
    let address = absolute(url);

    let identifier = match video_file(&address) {
        VideoFile::Cached(file) => return Some(file),
        VideoFile::Source(source) => source,
        _ => return None,
    };

    let file = autoreleasepool(|_| request_video_file(&identifier))?;
    remember_video_file(&address, &file);

    Some(file)
}

pub fn astral_picked_video_file(url: &NSURL) -> *mut NSURL {
    picked_video_path(url).map_or(core::ptr::null_mut(), |path| {
        Retained::autorelease_return(NSURL::fileURLWithPath(&NSString::from_str(&path)))
    })
}

pub fn astral_byte_range(header: Option<&NSString>, length: usize) -> NSRange {
    header
        .and_then(|header| {
            astral_core::app::picked_media::byte_range(&header.to_string(), length as u64)
        })
        .map_or(NSRange::new(NOT_FOUND, 0), |(start, count)| {
            NSRange::new(start as usize, count as usize)
        })
}
