use std::ops::Deref;
use std::sync::Arc;

use jni::errors::Result;
use jni::objects::JObject;
use jni::refs::Global;
use jni::{AttachConfig, Env, JavaVM, ScopeToken};

/// A Java object kept alive by every clone of this handle.
#[derive(Clone)]
pub struct GlobalRef(Arc<Global<JObject<'static>>>);

impl GlobalRef {
    pub fn as_obj(&self) -> &JObject<'static> {
        &self.0
    }
}

impl Deref for GlobalRef {
    type Target = JObject<'static>;

    fn deref(&self) -> &JObject<'static> {
        self.as_obj()
    }
}

impl AsRef<JObject<'static>> for GlobalRef {
    fn as_ref(&self) -> &JObject<'static> {
        self.as_obj()
    }
}

pub fn keep<'any>(env: &Env, object: impl AsRef<JObject<'any>>) -> Result<GlobalRef> {
    Ok(GlobalRef(Arc::new(env.new_global_ref(object.as_ref())?)))
}

/// Runs `work` on this thread, attaching it to the Java VM first if needed.
pub fn attached<T>(vm: &JavaVM, work: impl FnOnce(&mut Env) -> T) -> Result<T> {
    let mut scope = ScopeToken::default();
    let mut guard =
        unsafe { vm.attach_current_thread_guard(|| AttachConfig::default().scoped(true), &mut scope)? };

    Ok(work(guard.borrow_env_mut()))
}
