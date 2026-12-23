use std::mem::ManuallyDrop;
use std::ops::Deref;
use std::sync::Arc;

use jni::errors::Result;
use jni::objects::{JByteArray, JByteBuffer, JClass, JObject, JObjectArray, JString, JThrowable};
use jni::refs::{Global, Weak};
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
    let mut guard = unsafe {
        vm.attach_current_thread_guard(|| AttachConfig::default().scoped(true), &mut scope)?
    };

    Ok(work(guard.borrow_env_mut()))
}

/// A Java object this handle does not keep alive.
#[derive(Clone)]
pub struct WeakRef(Arc<Weak<JObject<'static>>>);

impl WeakRef {
    pub fn upgrade_local<'local>(&self, env: &mut Env<'local>) -> Result<Option<JObject<'local>>> {
        self.0.upgrade_local(env)
    }

    pub fn upgrade_global(&self, env: &Env) -> Result<Option<GlobalRef>> {
        Ok(self
            .0
            .upgrade_global(env)?
            .map(|held| GlobalRef(Arc::new(held))))
    }

    pub fn is_same_object(&self, env: &Env, object: &JObject) -> Result<bool> {
        env.is_same_object(&*self.0, object)
    }

    pub fn is_garbage_collected(&self, env: &Env) -> Result<bool> {
        self.0.is_garbage_collected(env)
    }
}

pub fn watch(env: &Env, object: &JObject) -> Result<WeakRef> {
    Ok(WeakRef(Arc::new(env.new_weak_ref(object)?)))
}

/// Java object types that wrap a plain reference, so one can be viewed as another.
///
/// # Safety
///
/// Implementors are transparent wrappers around `JObject`.
pub unsafe trait Wrapper: Sized {}

unsafe impl Wrapper for JByteArray<'_> {}
unsafe impl Wrapper for JByteBuffer<'_> {}
unsafe impl Wrapper for JClass<'_> {}
unsafe impl Wrapper for JObjectArray<'_> {}
unsafe impl Wrapper for JString<'_> {}
unsafe impl Wrapper for JThrowable<'_> {}

/// Treats an object as the type its Java API promises, without asking Java again.
pub fn typed<'local, T: Wrapper + 'local>(object: impl Into<JObject<'local>>) -> T {
    const { assert!(size_of::<T>() == size_of::<JObject>()) };
    let object = ManuallyDrop::new(object.into());

    unsafe { core::mem::transmute_copy(&*object) }
}

pub fn typed_ref<'object, T: Wrapper>(object: &'object JObject) -> &'object T {
    const { assert!(size_of::<T>() == size_of::<JObject>()) };

    unsafe { &*core::ptr::from_ref(object).cast::<T>() }
}
