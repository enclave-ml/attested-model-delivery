# Builds libpayload.so for Microdroid: the Rust payload, llama.cpp, and a link-time stub
# for AVF's libvm_payload. Called by the Android library's Gradle build through the NDK.
cmake_minimum_required(VERSION 3.22.1)
project(pvm_payload LANGUAGES C CXX)

if(NOT ANDROID)
    message(FATAL_ERROR "Build the payload through the Android NDK (the pvm Gradle module)")
endif()

# Android 15+ needs 16 KB page alignment, for llama.cpp's libraries too.
set(PAGE_FLAGS "-Wl,-z,max-page-size=16384 -Wl,-z,common-page-size=16384")
set(CMAKE_SHARED_LINKER_FLAGS "${CMAKE_SHARED_LINKER_FLAGS} ${PAGE_FLAGS}")

add_subdirectory(third_party/llama.cpp EXCLUDE_FROM_ALL)

# Cargo builds the Rust part as a static library, linked with the NDK's clang for this API level.
find_program(CARGO cargo HINTS "$ENV{HOME}/.cargo/bin" "$ENV{CARGO_HOME}/bin" REQUIRED)
get_filename_component(NDK_BIN "${CMAKE_C_COMPILER}" DIRECTORY)
string(REGEX REPLACE "^android-" "" API_LEVEL "${ANDROID_PLATFORM}")
set(RUST_LINKER "${NDK_BIN}/aarch64-linux-android${API_LEVEL}-clang")
if(NOT EXISTS "${RUST_LINKER}")
    message(FATAL_ERROR "No NDK linker for API ${API_LEVEL}: ${RUST_LINKER}")
endif()

set(RUST_TARGET aarch64-linux-android)
set(RUST_TARGET_DIR "${CMAKE_BINARY_DIR}/cargo")
set(RUST_LIBRARY "${RUST_TARGET_DIR}/${RUST_TARGET}/release/libpvm_payload.a")
file(GLOB_RECURSE RUST_SOURCES CONFIGURE_DEPENDS
    "${CMAKE_CURRENT_SOURCE_DIR}/src/*.rs"
    "${CMAKE_CURRENT_SOURCE_DIR}/../protocol/rust/src/*.rs")
add_custom_command(
    OUTPUT "${RUST_LIBRARY}"
    COMMAND ${CMAKE_COMMAND} -E env
        "CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=${RUST_LINKER}"
        "CARGO_TARGET_DIR=${RUST_TARGET_DIR}"
        "${CARGO}" build --locked --release --target ${RUST_TARGET}
        --manifest-path "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml"
    DEPENDS "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml" "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.lock" ${RUST_SOURCES}
    VERBATIM)
add_custom_target(payload_rust DEPENDS "${RUST_LIBRARY}")

# The NDK has no libvm_payload.so to link against, so build AVF's stub with the right SONAME.
# It must not be a CMake target: Gradle would package it and shadow the VM's real library.
set(STUB_DIR "${CMAKE_BINARY_DIR}/stub")
set(STUB "${STUB_DIR}/libvm_payload.so")
add_custom_command(
    OUTPUT "${STUB}"
    COMMAND ${CMAKE_COMMAND} -E make_directory "${STUB_DIR}"
    COMMAND ${CMAKE_C_COMPILER} --target=${CMAKE_C_COMPILER_TARGET} -shared -nostdlib
        -Wl,-soname,libvm_payload.so -Wl,-z,max-page-size=16384
        -Wl,--version-script=${CMAKE_CURRENT_SOURCE_DIR}/avf/libvm_payload.map.txt
        -Wl,--undefined-version -o "${STUB}" "${CMAKE_CURRENT_SOURCE_DIR}/avf/stub.c"
    DEPENDS avf/stub.c avf/libvm_payload.map.txt
    VERBATIM)
add_custom_target(vm_payload_stub DEPENDS "${STUB}")

# llama_abi.c is the only C source: it reports llama.h struct sizes to the Rust code.
add_library(payload SHARED llama_abi.c)
add_dependencies(payload payload_rust vm_payload_stub)
target_compile_options(payload PRIVATE -Wall -Wextra -fstack-protector-strong)
target_link_libraries(payload PRIVATE
    -Wl,--whole-archive "${RUST_LIBRARY}" -Wl,--no-whole-archive
    llama log)
target_link_options(payload PRIVATE "-L${STUB_DIR}" -Wl,--no-as-needed -lvm_payload)
