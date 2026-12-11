#![cfg_attr(target_os = "ios", no_main)]

#[cfg(target_os = "ios")]
mod handler;

#[cfg(not(target_os = "ios"))]
fn main() {}
