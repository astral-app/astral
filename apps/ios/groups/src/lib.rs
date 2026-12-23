#[cfg(target_os = "ios")]
#[used]
#[unsafe(link_section = "__DATA,__mod_init_func")]
static INSTALL: extern "C" fn() = install;

#[cfg(target_os = "ios")]
extern "C" fn install() {
    astral_app_group::install(astral_app_group::Fallback::Nothing);
}
