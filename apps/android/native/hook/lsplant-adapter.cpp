#include <jni.h>

#include <cstddef>
#include <string_view>

#include "lsplant.hpp"

extern "C" void *astral_inline_hook(void *target, void *replacement);
extern "C" bool astral_inline_unhook(void *target);
extern "C" void *astral_art_symbol(const char *name, size_t length);
extern "C" void *astral_art_symbol_prefix(const char *prefix, size_t length);

extern "C" __attribute__((visibility("default"))) bool astral_lsplant_init(JNIEnv *env) {
    const lsplant::InitInfo info{
        .inline_hooker = astral_inline_hook,
        .inline_unhooker = astral_inline_unhook,
        .art_symbol_resolver = [](std::string_view name) { return astral_art_symbol(name.data(), name.size()); },
        .art_symbol_prefix_resolver =
            [](std::string_view prefix) { return astral_art_symbol_prefix(prefix.data(), prefix.size()); },
        .generated_class_name = "AstralHook_",
        .generated_source_name = "astral",
    };
    return lsplant::Init(env, info);
}

extern "C" __attribute__((visibility("default"))) jobject astral_lsplant_hook(JNIEnv *env, jobject target,
                                                                              jobject hooker, jobject callback) {
    return lsplant::Hook(env, target, hooker, callback);
}
