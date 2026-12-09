#include <dobby.h>
#include <jni.h>
#include <sys/mman.h>
#include <unistd.h>

#include <cstdint>
#include <string>
#include <string_view>

#include "lsplant.hpp"
#include "xdl.h"

namespace {

void *art_handle = nullptr;

bool make_writable(void *target) {
    const auto page = static_cast<uintptr_t>(sysconf(_SC_PAGESIZE));
    const auto start = reinterpret_cast<uintptr_t>(target) & ~(page - 1);
    return mprotect(reinterpret_cast<void *>(start), page * 2, PROT_READ | PROT_WRITE | PROT_EXEC) == 0;
}

void *inline_hook(void *target, void *replacement) {
    if (!make_writable(target)) return nullptr;
    void *original = nullptr;
    return DobbyHook(target, reinterpret_cast<dobby_dummy_func_t>(replacement),
                     reinterpret_cast<dobby_dummy_func_t *>(&original)) == 0
               ? original
               : nullptr;
}

bool inline_unhook(void *target) { return DobbyDestroy(target) == 0; }

void *art_symbol(std::string_view name) {
    const std::string symbol(name);
    if (void *found = xdl_sym(art_handle, symbol.c_str(), nullptr)) return found;
    return xdl_dsym(art_handle, symbol.c_str(), nullptr);
}

void *art_symbol_prefix(std::string_view prefix) {
    const std::string symbol(prefix);
    if (void *found = xdl_sym(art_handle, symbol.c_str(), nullptr)) return found;
    return xdl_dsym_prefix(art_handle, symbol.c_str(), nullptr);
}

}

extern "C" __attribute__((visibility("default"))) bool astral_hook_init(JNIEnv *env) {
    if (art_handle == nullptr) art_handle = xdl_open("libart.so", XDL_DEFAULT);
    if (art_handle == nullptr) return false;
    const lsplant::InitInfo info{
        .inline_hooker = inline_hook,
        .inline_unhooker = inline_unhook,
        .art_symbol_resolver = art_symbol,
        .art_symbol_prefix_resolver = art_symbol_prefix,
        .generated_class_name = "AstralHook_",
        .generated_source_name = "astral",
    };
    return lsplant::Init(env, info);
}

extern "C" __attribute__((visibility("default"))) jobject astral_hook_method(JNIEnv *env, jobject target,
                                                                             jobject hooker, jobject callback) {
    return lsplant::Hook(env, target, hooker, callback);
}

extern "C" __attribute__((visibility("default"))) bool astral_hook_unhook(JNIEnv *env, jobject target) {
    return lsplant::UnHook(env, target);
}

extern "C" __attribute__((visibility("default"))) bool astral_hook_deoptimize(JNIEnv *env, jobject method) {
    return lsplant::Deoptimize(env, method);
}

extern "C" __attribute__((visibility("default"))) void *astral_hook_inline(void *target, void *replacement) {
    return inline_hook(target, replacement);
}
