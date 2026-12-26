cmake_minimum_required(VERSION 3.22.1)
project(tonus_oboe LANGUAGES C CXX)

set(TONUS_FFI_LIB "${CMAKE_CURRENT_SOURCE_DIR}/../../../prebuilt/${ANDROID_ABI}/libtonus_ffi.a")
if(NOT EXISTS "${TONUS_FFI_LIB}")
    message(FATAL_ERROR "Missing prebuilt Rust library: ${TONUS_FFI_LIB}. Run scripts/build_android_libs.sh first.")
endif()

add_library(tonus_ffi STATIC IMPORTED)
set_target_properties(tonus_ffi PROPERTIES IMPORTED_LOCATION "${TONUS_FFI_LIB}")

add_library(tonus_oboe SHARED
    tonus_oboe_engine.cpp
    tonus_kernel_jni.cpp
)

target_include_directories(tonus_oboe PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/../../../../../bindings/include"
    "${CMAKE_CURRENT_SOURCE_DIR}/../../../../../core/include"
)

target_link_libraries(tonus_oboe
    tonus_ffi
    aaudio
    log
    m
    dl
)
