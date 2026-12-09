use core::cell::RefCell;
use core::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyClass, AnyObject, Bool, NSObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send};
use objc2_core_foundation::CGRect;
use objc2_foundation::NSURL;
use objc2_ui_kit::{UIResponder, UIView};

use super::views::layer_of;

use super::{
    AVLayerVideoGravityResizeAspect, AVPlayerItemDidPlayToEndTimeNotification, ns, remove_observers,
};

#[derive(Default)]
pub(super) struct VideoState {
    player: RefCell<Option<Retained<AnyObject>>>,
    end_observer: RefCell<Option<Retained<AnyObject>>>,
}

impl Drop for VideoState {
    fn drop(&mut self) {
        if let Some(observer) = self.end_observer.take() {
            remove_observers(vec![observer]);
        }

        if let Some(player) = self.player.take() {
            let _: () = unsafe { msg_send![&*player, pause] };
        }
    }
}

define_class!(
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[name = "AstralSheetVideoView"]
    #[thread_kind = MainThreadOnly]
    #[ivars = VideoState]
    pub(super) struct VideoView;

    impl VideoView {
        #[unsafe(method(layerClass))]
        fn layer_class() -> &'static AnyClass {
            class!(AVPlayerLayer)
        }
    }
);

impl VideoView {
    pub(super) fn create(address: &str, marker: MainThreadMarker) -> Retained<Self> {
        let view = Self::alloc(marker).set_ivars(VideoState::default());
        let view: Retained<Self> = unsafe { msg_send![super(view), initWithFrame: CGRect::ZERO] };
        let url = address
            .starts_with("https://")
            .then(|| NSURL::URLWithString(&ns(address)))
            .flatten();

        let Some(url) = url else {
            return view;
        };

        let player: Retained<AnyObject> =
            unsafe { msg_send![class!(AVPlayer), playerWithURL: &*url] };

        let _: () = unsafe { msg_send![&*player, setMuted: true] };
        let layer = layer_of(&view);
        let _: () = unsafe { msg_send![&*layer, setPlayer: &*player] };
        let _: () = unsafe { msg_send![&*layer, setVideoGravity: AVLayerVideoGravityResizeAspect] };

        let center: Retained<AnyObject> =
            unsafe { msg_send![class!(NSNotificationCenter), defaultCenter] };

        let main: Retained<AnyObject> = unsafe { msg_send![class!(NSOperationQueue), mainQueue] };
        let item: Option<Retained<AnyObject>> = unsafe { msg_send![&*player, currentItem] };
        let weak_player = Weak::from_retained(&player);
        let looped = RcBlock::new(move |_: NonNull<AnyObject>| {
            let Some(player) = weak_player.load() else {
                return;
            };

            let replay = Weak::from_retained(&player);
            let restart = RcBlock::new(move |_: Bool| {
                if let Some(player) = replay.load() {
                    let _: () = unsafe { msg_send![&*player, play] };
                }
            });
            let start = time_zero();

            let _: () =
                unsafe { msg_send![&*player, seekToTime: start, completionHandler: &*restart] };
        });

        let observer: Retained<AnyObject> = unsafe {
            msg_send![&*center, addObserverForName: AVPlayerItemDidPlayToEndTimeNotification, object: item.as_deref(), queue: &*main, usingBlock: &*looped]
        };

        let _: () = unsafe { msg_send![&*player, play] };
        view.ivars().end_observer.replace(Some(observer));
        view.ivars().player.replace(Some(player));

        view
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CMTime {
    value: i64,
    timescale: i32,
    flags: u32,
    epoch: i64,
}

unsafe impl objc2::encode::Encode for CMTime {
    const ENCODING: objc2::encode::Encoding = objc2::encode::Encoding::Struct(
        "?",
        &[
            objc2::encode::Encoding::LongLong,
            objc2::encode::Encoding::Int,
            objc2::encode::Encoding::UInt,
            objc2::encode::Encoding::LongLong,
        ],
    );
}

unsafe extern "C" {
    static kCMTimeZero: CMTime;
}

fn time_zero() -> CMTime {
    unsafe { kCMTimeZero }
}
