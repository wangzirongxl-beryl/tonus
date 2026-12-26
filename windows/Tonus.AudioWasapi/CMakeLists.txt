cmake_minimum_required(VERSION 3.22)
project(TonusAudioWasapi LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

if(NOT WIN32)
    message(STATUS "TonusAudioWasapi targets Windows (IAudioClient3 / WASAPI); skipping build on non-Windows host.")
    return()
endif()

add_library(tonus_audio_wasapi SHARED wasapi_engine.cpp)
target_include_directories(tonus_audio_wasapi PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/../../bindings/include"
)
target_link_libraries(tonus_audio_wasapi PRIVATE
    avrt
    mmdevapi
    ole32
    "${CMAKE_CURRENT_SOURCE_DIR}/prebuilt/tonus_ffi.lib"
)
target_compile_definitions(tonus_audio_wasapi PRIVATE WIN32_LEAN_AND_MEAN NOMINMAX UNICODE _UNICODE)
target_compile_options(tonus_audio_wasapi PRIVATE /W4 /O2 /EHsc)
