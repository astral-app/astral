cmake_minimum_required(VERSION 3.28)
project(astral_hook C CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

set(VENDOR ${CMAKE_CURRENT_SOURCE_DIR}/../../../../vendor)
set(LSPLANT_JNI ${VENDOR}/lsplant/lsplant/src/main/jni)
set(LSPLANT_TEST ${VENDOR}/lsplant/test/src/main/jni)
set(XDL ${LSPLANT_TEST}/external/xDL/xdl/src/main/cpp)

set(LSPLANT_BUILD_SHARED OFF CACHE INTERNAL "" FORCE)
add_subdirectory(${LSPLANT_JNI} lsplant EXCLUDE_FROM_ALL)

set(DOBBY_DEBUG OFF CACHE INTERNAL "" FORCE)
set(DOBBY_GENERATE_SHARED OFF CACHE INTERNAL "" FORCE)
add_subdirectory(${VENDOR}/dobby dobby EXCLUDE_FROM_ALL)

add_library(astral_hook STATIC
        hook.cpp
        ${LSPLANT_TEST}/xdl.c
        ${XDL}/xdl_iterate.c
        ${XDL}/xdl_linker.c
        ${XDL}/xdl_lzma.c
        ${XDL}/xdl_util.c)
target_include_directories(astral_hook PRIVATE ${LSPLANT_TEST} ${XDL}/include ${LSPLANT_JNI}/include ${VENDOR}/dobby/include)
target_compile_options(astral_hook PRIVATE -fvisibility=hidden)
add_dependencies(astral_hook lsplant_static dex_builder_static dobby_static)
