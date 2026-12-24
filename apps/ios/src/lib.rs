#[cfg(target_os = "ios")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(all(target_os = "ios", astral_dependencies))]
#[unsafe(no_mangle)]
#[unsafe(link_section = "__DATA,.dep-v0")]
pub static AUDITABLE_VERSION_INFO: [u8; include_bytes!(env!("ASTRAL_DEPENDENCIES")).len()] =
    *include_bytes!(env!("ASTRAL_DEPENDENCIES"));

#[cfg(target_os = "ios")]
mod assets;

#[cfg(all(target_os = "ios", linux_host))]
mod availability;

#[cfg(target_os = "ios")]
mod host;

#[cfg(target_os = "ios")]
mod interface;

#[cfg(target_os = "ios")]
mod launch;

#[cfg(target_os = "ios")]
mod phoenix;

#[cfg(target_os = "ios")]
mod runtime;
