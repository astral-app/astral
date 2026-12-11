use core::time::Duration;
use std::sync::mpsc;

use dispatch2::{DispatchQoS, DispatchQueue, DispatchTime, GlobalQueueIdentifier};

use crate::runtime::shared::Sendable;

use super::MAIN_WAIT;

pub(super) fn is_main_thread() -> bool {
    unsafe { libc::pthread_main_np() != 0 }
}

pub(super) fn main_async(work: impl FnOnce() + 'static) {
    let work = Sendable(work);
    DispatchQueue::main().exec_async(move || (work.into_inner())());
}

pub(super) fn main_after(delay: Duration, work: impl FnOnce() + 'static) {
    let work = Sendable(work);
    let when = DispatchTime::try_from(delay).unwrap_or(DispatchTime::NOW);
    let _ = DispatchQueue::main().after(when, move || (work.into_inner())());
}

pub(super) fn background(work: impl FnOnce() + Send + 'static) {
    DispatchQueue::global_queue(GlobalQueueIdentifier::QualityOfService(
        DispatchQoS::UserInitiated,
    ))
    .exec_async(work);
}

pub(super) fn on_main<T: Send + 'static>(work: impl FnOnce() -> T + 'static) -> T {
    if is_main_thread() {
        return work();
    }

    let (sender, receiver) = mpsc::channel();
    let work = Sendable(work);
    DispatchQueue::main().exec_sync(move || {
        let _ = sender.send((work.into_inner())());
    });

    receiver.recv().expect("main queue ran the work")
}

pub(super) fn on_main_within<T: Send + 'static>(work: impl FnOnce() -> T + 'static) -> Option<T> {
    if is_main_thread() {
        return Some(work());
    }

    let (sender, receiver) = mpsc::channel();
    let work = Sendable(work);
    DispatchQueue::main().exec_async(move || {
        let _ = sender.send((work.into_inner())());
    });

    receiver.recv_timeout(MAIN_WAIT).ok()
}
