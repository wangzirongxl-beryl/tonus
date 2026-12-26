# Kotlin Bindings (`tonus-core`)

The Android/Kotlin Gradle module lives at `android/tonus-core/` (`:tonus-core` in `android/settings.gradle.kts`), paired with the native C++20 **AAudio** JNI module at `android/audio-oboe/` (`:audio-oboe`). Note: the module directory retains the roadmap name `audio-oboe`, while the implementation uses Android's native `<aaudio/AAudio.h>` C API directly (zero external Oboe download required) linked against Rust `libtonus_ffi.a`.
