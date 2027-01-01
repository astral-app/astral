use core::time::Duration;

use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{AllocAnyThread, class, define_class, msg_send, sel};
use objc2_foundation::NSString;

unsafe extern "C" {
    static NSRunLoopCommonModes: &'static NSString;
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "AstralScrollFrames"]
    struct ScrollFrames;

    impl ScrollFrames {
        #[unsafe(method(tick:))]
        fn tick(&self, link: &AnyObject) {
            let shown: f64 = unsafe { msg_send![link, timestamp] };
            let next: f64 = unsafe { msg_send![link, targetTimestamp] };
            let budget = Duration::try_from_secs_f64(next - shown).unwrap_or_default();

            if !astral_core::diagnostics::frame_blame::scroll_frame(budget) {
                let _: () = unsafe { msg_send![link, invalidate] };
            }
        }
    }
);

fn start() {
    let counter: Retained<ScrollFrames> = unsafe { msg_send![ScrollFrames::alloc(), init] };

    let link: Retained<AnyObject> = unsafe {
        msg_send![class!(CADisplayLink), displayLinkWithTarget: &*counter, selector: sel!(tick:)]
    };

    let run_loop: Retained<AnyObject> = unsafe { msg_send![class!(NSRunLoop), mainRunLoop] };

    let _: () =
        unsafe { msg_send![&*link, addToRunLoop: &*run_loop, forMode: NSRunLoopCommonModes] };
}

/// Counts frames until no list moves any more.
pub fn count() {
    DispatchQueue::main().exec_async(start);
}
