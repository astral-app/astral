#!/bin/sh
set -eu

cd "$1"
rm -rf simpleperf shader-tools prebuilt python-packages sources/third_party ndk-gdb ndk-lldb

cd toolchains/llvm/prebuilt/*
rm -rf musl python3 lib/x86_64-w64-windows-gnu lib/liblldb.* lib/libclang.* lib/python3*
for tool in clang-check clang-tidy clangd clang-scan-deps clang-format llvm-bolt dsymutil llvm-dwp llvm-cfi-verify sancov; do
    rm -f "bin/$tool"
done
rm -f bin/lldb*
for abi in riscv64-linux-android i686-linux-android arm-linux-androideabi; do
    rm -rf "sysroot/usr/lib/$abi" "sysroot/usr/include/$abi"
done
for runtime in lib/clang/*/lib/linux; do
    rm -rf "$runtime/arm" "$runtime/i386" "$runtime/riscv64"
    find "$runtime" -maxdepth 1 \( -name '*-arm-*' -o -name '*-i686-*' -o -name '*-riscv64-*' \) -delete
done
