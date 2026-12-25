use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};

const FAIR: isize = 1;

pub fn read() {
    let process: Retained<AnyObject> = unsafe { msg_send![class!(NSProcessInfo), processInfo] };
    let low_power: bool = unsafe { msg_send![&*process, isLowPowerModeEnabled] };
    let heat: isize = unsafe { msg_send![&*process, thermalState] };

    astral_core::app::set_power_saving(low_power || heat >= FAIR);
}
