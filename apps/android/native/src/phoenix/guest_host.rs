use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::runtime::java::GlobalRef;
use astral_core::app::bridge_traffic::{self, Outgoing};
use astral_core::app::guest_event::Remaining;
use astral_core::app::{self, guest_event};
use astral_core::support::executor;
use astral_core::wire::{host_calls, host_taps, loops};
use jni::Env;
use jni::errors::Result;
use jni::objects::{JByteArray, JClass, JObject, JValue};
use jni::sys::jlong;

use crate::runtime::bridge::log;

use super::guest_traffic;

use crate::{launch::activities, launch::startup, runtime::java, runtime::reflection};

const BRIDGE_PACKAGES: [&str; 2] = [
    "com.discord.nativeapp.leyline.bridge",
    "com.discord.nativeapp.bridge",
];

const FUNCTION0: &str = "kotlin.jvm.functions.Function0";
const GUEST_EVENT_PASS: i32 = 0;
const MINIMUM_HOST_REQUEST: usize = 16;
const HOST_REQUEST_KIND: u8 = 1;
const EVENT_ARGUMENT: i32 = 1;
const MENU_CLOSES_WITHIN: Duration = Duration::from_millis(350);

thread_local! {
    static DELIVERING: Cell<bool> = const { Cell::new(false) };
    static RESENDING: Cell<bool> = const { Cell::new(false) };
    static SENDING_EVENT: Cell<bool> = const { Cell::new(false) };
}

static CAPTURING: AtomicBool = AtomicBool::new(false);
static HOST: Mutex<Option<GlobalRef>> = Mutex::new(None);
static APPLY_OPS: OnceLock<GlobalRef> = OnceLock::new();
static HOST_INVOKE: OnceLock<GlobalRef> = OnceLock::new();
static EVENT_METHOD: OnceLock<EventMethod> = OnceLock::new();
static WORKER: OnceLock<GlobalRef> = OnceLock::new();

pub fn set_capturing(capturing: bool) {
    CAPTURING.store(capturing, Ordering::Relaxed);
}

fn capturing() -> bool {
    CAPTURING.load(Ordering::Relaxed)
}

fn host() -> Option<GlobalRef> {
    HOST.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

fn remember_host(env: &mut Env, host: &JObject) -> Result<()> {
    let mut held = HOST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    if let Some(current) = held.as_ref()
        && env.is_same_object(current.as_obj(), host)?
    {
        return Ok(());
    }

    *held = Some(java::keep(env, host)?);
    Ok(())
}

fn worker<'local>(env: &mut Env<'local>) -> Result<JObject<'local>> {
    if let Some(handler) = WORKER.get() {
        return env.new_local_ref(handler.as_obj());
    }

    let name = env.new_string("astral-wire")?;
    let thread = env.new_object(
        jni::jni_str!("android/os/HandlerThread"),
        jni::jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&name)],
    )?;
    env.call_method(&thread, jni::jni_str!("start"), jni::jni_sig!("()V"), &[])?;
    let looper = env
        .call_method(
            &thread,
            jni::jni_str!("getLooper"),
            jni::jni_sig!("()Landroid/os/Looper;"),
            &[],
        )?
        .l()?;
    let handler = env.new_object(
        jni::jni_str!("android/os/Handler"),
        jni::jni_sig!("(Landroid/os/Looper;)V"),
        &[JValue::Object(&looper)],
    )?;
    let global = java::keep(env, &handler)?;
    env.new_local_ref(WORKER.get_or_init(|| global).as_obj())
}

fn post_after<F>(env: &mut Env, delay_ms: jlong, work: F) -> Result<()>
where
    F: for<'any> FnOnce(&mut Env<'any>) -> Result<()> + Send + 'static,
{
    let handler = worker(env)?;
    java::post_delayed(env, &handler, delay_ms, "run astral's ViewWire work", work)
}

fn post<F>(env: &mut Env, work: F) -> Result<()>
where
    F: for<'any> FnOnce(&mut Env<'any>) -> Result<()> + Send + 'static,
{
    post_after(env, 0, work)
}

fn int_value(env: &mut Env, boxed: &JObject) -> Result<i32> {
    env.call_method(boxed, jni::jni_str!("intValue"), jni::jni_sig!("()I"), &[])?
        .i()
}

fn byte_argument(env: &mut Env, chain: &JObject, index: i32) -> Result<Option<Vec<u8>>> {
    let value = java::argument(env, chain, index)?;

    if value.is_null() {
        return Ok(None);
    }

    Ok(Some(env.convert_byte_array(
        crate::runtime::java::typed::<JByteArray>(value),
    )?))
}

fn capture(batch: &[u8]) {
    if capturing() {
        startup::capture_batch(batch);
    }
}

fn applied_ops<'local>(env: &mut Env<'local>, chain: &JObject<'local>) -> Result<JObject<'local>> {
    let host = java::this_object(env, chain)?;
    remember_host(env, &host)?;
    let ops = byte_argument(env, chain, 0)?.unwrap_or_default();
    let length = java::argument(env, chain, 1)?;
    let length = usize::try_from(int_value(env, &length)?)
        .unwrap_or(0)
        .min(ops.len());
    let batch = &ops[..length];

    if DELIVERING.with(Cell::get) {
        capture(batch);
        app::shown_screen::note(batch);
        return java::proceed(env, chain);
    }

    capture(batch);
    let rewritten = (!batch.is_empty()).then(|| app::rewrite(batch)).flatten();
    app::shown_screen::note(rewritten.as_deref().unwrap_or(batch));

    let result = match &rewritten {
        Some(rewritten) => {
            capture(rewritten);
            let array = JObject::from(env.byte_array_from_slice(rewritten)?);
            let size = java::boxed_int(env, i32::try_from(rewritten.len()).unwrap_or(i32::MAX))?;
            reflection::proceed_with(env, chain, &[&array, &size])?
        }
        None => java::proceed(env, chain)?,
    };

    schedule_tween(env);
    schedule_retry(env);
    Ok(result)
}

fn apply(env: &mut Env, ops: &[u8]) -> Result<()> {
    let (Some(host), Some(method)) = (host(), APPLY_OPS.get()) else {
        return Ok(());
    };

    let array = JObject::from(env.byte_array_from_slice(ops)?);
    let size = java::boxed_int(env, i32::try_from(ops.len()).unwrap_or(i32::MAX))?;
    DELIVERING.with(|delivering| delivering.set(true));
    let delivered = reflection::invoke(env, method.as_obj(), host.as_obj(), &[&array, &size]);
    DELIVERING.with(|delivering| delivering.set(false));

    match delivered {
        Ok(_) => {
            schedule_tween(env);
        }
        Err(error) => {
            let described = java::describe_failure(env, &error);
            log(&format!(
                "Failed to deliver astral's ViewWire update: {described}"
            ));
        }
    }

    Ok(())
}

fn apply_if_any(env: &mut Env, ops: &[u8]) -> Result<()> {
    if ops.is_empty() {
        return Ok(());
    }

    apply(env, ops)
}

fn flush(env: &mut Env) -> Result<()> {
    if host().is_none() {
        return Ok(());
    }

    let applied = apply_if_any(env, &app::pending_updates());
    schedule_retry(env);
    applied
}

fn schedule_retry(env: &mut Env) {
    let Some(delay) = app::decoration_retry::plan() else {
        return;
    };

    let delay = jlong::try_from(delay.as_millis()).unwrap_or(jlong::MAX);
    let scheduled = post_after(env, delay, |env| {
        app::decoration_retry::begin();
        flush(env)
    });

    if scheduled.is_err() {
        app::decoration_retry::begin();
    }

    java::log_failure(env, "schedule waiting decorations", scheduled);
}

pub fn deliver(env: &mut Env, ops: Vec<u8>) -> Result<()> {
    post(env, move |env| apply(env, &ops))
}

pub fn post_pending_updates(env: &mut Env) -> Result<()> {
    post(env, flush)
}

fn uptime_ms(env: &mut Env) -> Result<f64> {
    let uptime = env
        .call_static_method(
            jni::jni_str!("android/os/SystemClock"),
            jni::jni_str!("uptimeMillis"),
            jni::jni_sig!("()J"),
            &[],
        )?
        .j()?;
    Ok(uptime as f64)
}

fn tween_frame(env: &mut Env) -> Result<()> {
    let applied = uptime_ms(env).and_then(|now| apply_if_any(env, &app::tween_frame(now)));
    schedule_tween(env);
    applied
}

pub fn wake_tweens(env: &mut Env) -> Result<()> {
    post(env, |env| {
        schedule_tween(env);
        Ok(())
    })
}

fn schedule_tween(env: &mut Env) {
    if !app::tweens_active() {
        return;
    }

    let Some(plan) = uptime_ms(env).ok().and_then(loops::plan) else {
        return;
    };

    let scheduled = post_after(env, plan.delay_ms as jlong, move |env| {
        if loops::begin(plan.ticket) {
            tween_frame(env)?;
        }

        Ok(())
    });

    if scheduled.is_err() {
        loops::begin(plan.ticket);
    }

    java::log_failure(env, "schedule a ViewWire tween frame", scheduled);
}

fn send_unhooked<'local>(
    env: &mut Env<'local>,
    invoke: &GlobalRef,
    host: &JObject,
    frame: &[u8],
) -> Result<JObject<'local>> {
    RESENDING.with(|resending| resending.set(true));
    let sent = env
        .byte_array_from_slice(frame)
        .map(JObject::from)
        .and_then(|array| reflection::invoke(env, invoke.as_obj(), host, &[&array]));
    RESENDING.with(|resending| resending.set(false));
    sent
}

fn host_call<'local>(env: &mut Env<'local>, chain: &JObject<'local>) -> Result<JObject<'local>> {
    let Some(frame) = byte_argument(env, chain, 0)? else {
        return java::proceed(env, chain);
    };

    if frame.len() < MINIMUM_HOST_REQUEST
        || frame[0] != HOST_REQUEST_KIND
        || RESENDING.with(Cell::get)
    {
        return java::proceed(env, chain);
    }

    app::bridge_compare::bridge_call(&frame);

    if host_calls::claimed(&frame) {
        return Ok(JObject::null());
    }

    let outgoing = match guest_traffic::caller(env, chain)? {
        Some(guest) => bridge_traffic::outgoing(guest, &frame),
        None => Outgoing::Pass,
    };

    let changed = match outgoing {
        Outgoing::Taken => return Ok(JObject::null()),
        Outgoing::Changed(changed) => Some(changed),
        Outgoing::Pass => app::rewrite_host_call(&frame),
    };

    match changed {
        Some(rewritten) => {
            let array = JObject::from(env.byte_array_from_slice(&rewritten)?);
            reflection::proceed_with(env, chain, &[&array])
        }
        None => java::proceed(env, chain),
    }
}

pub fn invoke_host(env: &mut Env, frame: &[u8]) -> bool {
    invoke_host_answered(env, frame).is_some()
}

pub fn invoke_host_answered(env: &mut Env, frame: &[u8]) -> Option<Vec<u8>> {
    let host = host()?;

    send_as(env, host.as_obj(), frame)
}

/// Sends the phone a call as if Phoenix made it on `host`; no hook of astral's sees it.
pub(super) fn send_as(env: &mut Env, host: &JObject, frame: &[u8]) -> Option<Vec<u8>> {
    let invoke = HOST_INVOKE.get()?;

    match send_unhooked(env, invoke, host, frame) {
        Ok(answer) => Some(answer_bytes(env, answer)),
        Err(error) => {
            let described = java::describe_failure(env, &error);
            log(&format!(
                "Failed to send a host call to Phoenix: {described}"
            ));
            None
        }
    }
}

fn answer_bytes(env: &mut Env, answer: JObject) -> Vec<u8> {
    if answer.is_null() {
        return Vec::new();
    }

    let is_bytes = env
        .is_instance_of(&answer, jni::jni_str!("[B"))
        .unwrap_or(false);

    if !is_bytes {
        return Vec::new();
    }

    env.convert_byte_array(crate::runtime::java::typed::<jni::objects::JByteArray>(
        answer,
    ))
    .unwrap_or_default()
}

fn hook_host_calls(env: &mut Env, class: &JClass) -> Result<()> {
    let bytes = env.find_class(jni::jni_str!("[B"))?;

    let invoke = match java::declared_method(env, class, "invoke", &[&bytes]) {
        Ok(invoke) => invoke,
        Err(jni::errors::Error::JavaException) => {
            env.exception_clear();
            log("GuestHost has no invoke method; host calls are not rewritten");
            return Ok(());
        }
        Err(other) => return Err(other),
    };

    env.call_method(
        &invoke,
        jni::jni_str!("setAccessible"),
        jni::jni_sig!("(Z)V"),
        &[JValue::Bool(true)],
    )?;
    let _ = HOST_INVOKE.set(java::keep(env, &invoke)?);
    java::hook(env, &invoke, host_call)?;
    log("Hooked GuestHost.invoke for host calls");
    Ok(())
}

fn dismiss_message_menu(env: &mut Env) -> Result<()> {
    let Some(activity) = activities::main(env)? else {
        return Ok(());
    };

    env.call_method(
        &activity,
        jni::jni_str!("onBackPressed"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    Ok(())
}

fn handled(env: &mut Env, event: &[u8]) -> Result<bool> {
    if let Some(row) = guest_event::closing_row(event) {
        java::on_main(env, dismiss_message_menu)?;
        executor::after(MENU_CLOSES_WITHIN, move || {
            app::pressable::press(&row);
        });

        return Ok(true);
    }

    Ok(guest_event::handle(event) != GUEST_EVENT_PASS)
}

struct EventMethod {
    enqueue: GlobalRef,
    function0: GlobalRef,
    unit: GlobalRef,
    static_dispatch: bool,
}

fn completion<'local>(env: &mut Env<'local>, method: &EventMethod) -> Result<JObject<'local>> {
    let function0 =
        crate::runtime::java::typed::<JClass>(env.new_local_ref(method.function0.as_obj())?);
    let unit = method.unit.clone();
    java::proxy(
        env,
        &function0,
        Arc::new(move |env, _| env.new_local_ref(unit.as_obj())),
    )
}

fn deliver_event(env: &mut Env, method: &EventMethod, host: &JObject, event: &[u8]) -> Result<()> {
    let done = completion(env, method)?;
    let event = JObject::from(env.byte_array_from_slice(event)?);

    if method.static_dispatch {
        let zero = java::boxed_int(env, 0)?;
        reflection::invoke(
            env,
            method.enqueue.as_obj(),
            &JObject::null(),
            &[host, &event, &done, &JObject::null(), &zero],
        )?;
    } else {
        reflection::invoke(env, method.enqueue.as_obj(), host, &[&event, &done])?;
    }

    Ok(())
}

fn send_event_now(env: &mut Env, event: &[u8]) -> Result<()> {
    let (Some(host), Some(method)) = (host(), EVENT_METHOD.get()) else {
        return Ok(());
    };

    SENDING_EVENT.with(|sending| sending.set(true));
    let delivered = deliver_event(env, method, host.as_obj(), event);
    SENDING_EVENT.with(|sending| sending.set(false));
    java::log_failure(env, "send an addon's view event", delivered);

    Ok(())
}

/// Hands Phoenix a view event that no part of the screen sent.
pub fn send_event(env: &mut Env, event: &[u8]) -> bool {
    if host().is_none() || EVENT_METHOD.get().is_none() {
        return false;
    }

    let event = event.to_vec();

    java::on_main(env, move |env| send_event_now(env, &event)).is_ok()
}

fn run_completion(env: &mut Env, done: &JObject) -> Result<()> {
    if done.is_null() {
        return Ok(());
    }

    let done = java::keep(env, done)?;
    java::on_main(env, move |env| {
        let class = reflection::class_of(env, done.as_obj())?;
        let invoke = reflection::method_named(env, &class, "invoke", &[])?;
        reflection::invoke(env, &invoke, done.as_obj(), &[])?;
        Ok(())
    })
}

fn guest_event_call<'local>(
    env: &mut Env<'local>,
    chain: &JObject<'local>,
    method: &EventMethod,
) -> Result<JObject<'local>> {
    if SENDING_EVENT.with(Cell::get) {
        return java::proceed(env, chain);
    }

    let event_index = i32::from(method.static_dispatch);

    let Some(event) = byte_argument(env, chain, event_index)? else {
        return java::proceed(env, chain);
    };

    let host = if method.static_dispatch {
        java::argument(env, chain, 0)?
    } else {
        java::this_object(env, chain)?
    };

    if let Some(before) = app::composer_event(&event) {
        let delivered = deliver_event(env, method, &host, &before);
        java::log_failure(env, "deliver the rewritten message text", delivered);
    }

    let handled = handled(env, &event)?;
    schedule_retry(env);

    if !handled {
        return java::proceed(env, chain);
    }

    let done = java::argument(env, chain, event_index + 1)?;
    run_completion(env, &done)?;
    Ok(JObject::null())
}

fn single<'local>(mut found: Vec<JObject<'local>>) -> Option<JObject<'local>> {
    (found.len() == 1).then(|| found.remove(0))
}

fn event_methods<'local>(
    env: &mut Env<'local>,
    class: &JClass,
    function0: &JClass,
) -> Result<(Option<JObject<'local>>, Option<JObject<'local>>)> {
    let void = reflection::primitive(env, "java/lang/Void")?;
    let int = reflection::primitive(env, "java/lang/Integer")?;
    let bytes = env.find_class(jni::jni_str!("[B"))?;
    let (mut legacy, mut dispatch) = (Vec::new(), Vec::new());

    for method in reflection::declared_methods(env, class)? {
        let returned = reflection::return_type(env, &method)?;

        if !reflection::same(env, &returned, &void)? {
            continue;
        }

        let parameters = reflection::parameter_types(env, &method)?;

        if parameters.len() == 2
            && reflection::same(env, &parameters[0], &bytes)?
            && reflection::same(env, &parameters[1], function0)?
        {
            legacy.push(method);
        } else if parameters.len() == 5
            && reflection::is_static(env, &method)?
            && reflection::same(env, &parameters[0], class)?
            && reflection::same(env, &parameters[1], &bytes)?
            && reflection::same(env, &parameters[2], function0)?
            && reflection::assignable(env, function0, &parameters[3])?
            && reflection::same(env, &parameters[4], &int)?
        {
            dispatch.push(method);
        }
    }

    Ok((single(legacy), single(dispatch)))
}

fn completion_result(env: &mut Env) -> Result<GlobalRef> {
    let result = env.new_object(jni::jni_str!("java/lang/Object"), jni::jni_sig!("()V"), &[])?;
    java::keep(env, result)
}

fn hook_events(env: &mut Env, class: &JClass) -> Result<()> {
    let function0 = java::discord_class(env, FUNCTION0, false)?
        .ok_or_else(|| reflection::missing(FUNCTION0))?;
    let (legacy, dispatch) = event_methods(env, class, &function0)?;
    let static_dispatch = legacy.is_none();

    let Some(enqueue) = legacy.or(dispatch) else {
        log("GuestHost has no event method; astral's settings rows stay inert");
        return Ok(());
    };

    let name = reflection::member_name(env, &enqueue)?;

    let method = EventMethod {
        enqueue: java::keep(env, &enqueue)?,
        function0: java::keep(env, &function0)?,
        unit: completion_result(env)?,
        static_dispatch,
    };

    let method = EVENT_METHOD.get_or_init(|| method);
    java::hook(env, &enqueue, move |env, chain| {
        guest_event_call(env, chain, method)
    })?;
    log(&format!("Hooked GuestHost.{name} for events"));
    Ok(())
}

fn watched_dispatch<'local>(
    env: &mut Env<'local>,
    chain: &JObject<'local>,
) -> Result<JObject<'local>> {
    let Some(guest) = guest_traffic::receiver(env, chain)? else {
        return java::proceed(env, chain);
    };

    let is_read = host_taps::watches_events()
        || app::bridge_compare::is_on()
        || guest_traffic::wants(env, chain, EVENT_ARGUMENT)?;

    let Some(dispatch) = is_read
        .then(|| byte_argument(env, chain, EVENT_ARGUMENT))
        .transpose()?
        .flatten()
    else {
        return java::proceed(env, chain);
    };

    let remaining = guest_event::observe_of(guest, &dispatch);
    schedule_retry(env);

    match remaining {
        Remaining::Everything => java::proceed(env, chain),
        Remaining::Nothing => java::boxed_bool(env, true),
        Remaining::Only(left) => {
            let left = JObject::from(env.byte_array_from_slice(&left)?);
            reflection::proceed_replacing(env, chain, EVENT_ARGUMENT, &left)
        }
    }
}

fn hook_dispatch(env: &mut Env) -> Result<()> {
    let names: Vec<String> = BRIDGE_PACKAGES
        .iter()
        .map(|package| format!("{package}.WasmRuntime"))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let runtime = java::first_discord_class(env, &names, false)?;
    let long = reflection::primitive(env, "java/lang/Long")?;
    let bytes = env.find_class(jni::jni_str!("[B"))?;
    let dispatch = java::declared_method(env, &runtime, "nativeDispatch", &[&long, &bytes])?;
    java::hook(env, &dispatch, watched_dispatch)?;
    let traffic = guest_traffic::install(env, &runtime, &dispatch);
    java::log_failure(env, "follow Phoenix's own traffic", traffic);
    log("Hooked WasmRuntime.nativeDispatch for the phone's events");
    Ok(())
}

fn guest_host_class<'local>(env: &mut Env<'local>) -> Result<JClass<'local>> {
    let names: Vec<String> = BRIDGE_PACKAGES
        .iter()
        .map(|package| format!("{package}.GuestHost"))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    java::first_discord_class(env, &names, false)
}

pub fn install(env: &mut Env) -> Result<()> {
    let class = guest_host_class(env)?;
    let bytes = env.find_class(jni::jni_str!("[B"))?;
    let int = reflection::primitive(env, "java/lang/Integer")?;
    let apply_ops = java::declared_method(env, &class, "applyOps", &[&bytes, &int])?;
    env.call_method(
        &apply_ops,
        jni::jni_str!("setAccessible"),
        jni::jni_sig!("(Z)V"),
        &[JValue::Bool(true)],
    )?;
    let _ = APPLY_OPS.set(java::keep(env, &apply_ops)?);
    java::hook(env, &apply_ops, applied_ops)?;
    let calls = hook_host_calls(env, &class);
    java::log_failure(env, "hook GuestHost host calls", calls);
    let events = hook_events(env, &class);
    java::log_failure(env, "hook GuestHost events", events);
    let dispatch = hook_dispatch(env);
    java::log_failure(env, "hook the phone's events", dispatch);
    log("Hooked GuestHost.applyOps");
    Ok(())
}
