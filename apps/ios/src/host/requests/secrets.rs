use astral_core::app::host::Reply;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{Message, class, msg_send};
use objc2_foundation::NSData;

use super::{
    SECRETS_SERVICE, STATUS_ITEM_NOT_FOUND, STATUS_SUCCESS, SecItemAdd, SecItemCopyMatching,
    SecItemDelete, SecItemUpdate, kSecAttrAccessible,
    kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly, kSecAttrAccount, kSecAttrService, kSecClass,
    kSecClassGenericPassword, kSecMatchLimit, kSecMatchLimitOne, kSecReturnData, kSecValueData, ns,
};

fn secret_query(name: &str) -> Retained<AnyObject> {
    let query: Retained<AnyObject> = unsafe { msg_send![class!(NSMutableDictionary), dictionary] };

    let entries: [(&AnyObject, Retained<AnyObject>); 3] = unsafe {
        [
            (kSecClass, kSecClassGenericPassword.retain()),
            (kSecAttrService, ns(SECRETS_SERVICE).into_super().into()),
            (kSecAttrAccount, ns(name).into_super().into()),
        ]
    };

    for (key, value) in entries {
        let _: () = unsafe { msg_send![&*query, setObject: &*value, forKey: key] };
    }

    query
}

pub(super) fn read_secret(name: &str) -> Reply {
    let query = secret_query(name);
    let yes: Retained<AnyObject> = unsafe { msg_send![class!(NSNumber), numberWithBool: true] };
    let _: () = unsafe { msg_send![&*query, setObject: &*yes, forKey: kSecReturnData] };
    let _: () = unsafe { msg_send![&*query, setObject: kSecMatchLimitOne, forKey: kSecMatchLimit] };
    let mut found: *mut AnyObject = core::ptr::null_mut();

    if unsafe { SecItemCopyMatching(&*query, &mut found) } != STATUS_SUCCESS {
        return Reply::Text(None);
    }

    let Some(found) = (unsafe { Retained::from_raw(found) }) else {
        return Reply::Text(None);
    };

    let data: Retained<NSData> = unsafe { Retained::cast_unchecked(found) };

    Reply::Text(String::from_utf8(data.to_vec()).ok())
}

fn set_stored_value(entries: &AnyObject, value: &str) {
    let data = NSData::with_bytes(value.as_bytes());

    unsafe {
        let _: () = msg_send![entries, setObject: &*data, forKey: kSecValueData];
        let _: () = msg_send![entries, setObject: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly, forKey: kSecAttrAccessible];
    }
}

pub(super) fn write_secret(name: &str, value: &str) -> Reply {
    let query = secret_query(name);

    if value.is_empty() {
        unsafe { SecItemDelete(&*query) };
        return Reply::Flag(true);
    }

    let changes: Retained<AnyObject> =
        unsafe { msg_send![class!(NSMutableDictionary), dictionary] };

    set_stored_value(&changes, value);
    let updated = unsafe { SecItemUpdate(&*query, &*changes) };

    if updated != STATUS_ITEM_NOT_FOUND {
        return Reply::Flag(updated == STATUS_SUCCESS);
    }

    set_stored_value(&query, value);

    Reply::Flag(unsafe { SecItemAdd(&*query, core::ptr::null_mut()) } == STATUS_SUCCESS)
}
