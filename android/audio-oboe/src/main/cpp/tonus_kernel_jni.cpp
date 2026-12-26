// Thin JNI bridge exposing the fixed 7-symbol `cabi-bytes v1` boundary
// from statically linked `libtonus_ffi.a` to `com.spina.tonus.generated.SpinaKernelBridge`.
// Zero duplicated logic; every returned `SpinaBuf` is copied to `jbyteArray` and freed via `spina_buf_free`.

#include <jni.h>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <vector>
#include "spina_kernel.h"

namespace {

jbyteArray copy_and_free(JNIEnv *env, SpinaBuf buf) {
    jsize n = (buf.ptr != nullptr && buf.len <= static_cast<size_t>(INT32_MAX))
                  ? static_cast<jsize>(buf.len)
                  : 0;
    jbyteArray out = env->NewByteArray(n);
    if (out != nullptr && n > 0) {
        env->SetByteArrayRegion(out, 0, n, reinterpret_cast<const jbyte *>(buf.ptr));
    }
    if (buf.ptr != nullptr) {
        spina_buf_free(buf);
    }
    return out;
}

jbyteArray make_error_json(JNIEnv *env, int32_t rc, const char *msg) {
    char tmp[160];
    int written = std::snprintf(tmp, sizeof(tmp), "{\"ok\":false,\"rc\":%d,\"error\":\"%s\"}", rc, msg);
    jsize n = written > 0 ? static_cast<jsize>(written) : 0;
    jbyteArray out = env->NewByteArray(n);
    if (out != nullptr && n > 0) {
        env->SetByteArrayRegion(out, 0, n, reinterpret_cast<const jbyte *>(tmp));
    }
    return out;
}

std::vector<uint8_t> read_bytes(JNIEnv *env, jbyteArray arr) {
    if (arr == nullptr) return {};
    jsize n = env->GetArrayLength(arr);
    if (n <= 0) return {};
    std::vector<uint8_t> buf(static_cast<size_t>(n));
    env->GetByteArrayRegion(arr, 0, n, reinterpret_cast<jbyte *>(buf.data()));
    return buf;
}

} // namespace

extern "C" {

JNIEXPORT jint JNICALL
Java_com_spina_tonus_generated_SpinaKernelBridge_spinaKernelAbiVersion(JNIEnv *, jobject) {
    return static_cast<jint>(spina_kernel_abi_version());
}

JNIEXPORT jbyteArray JNICALL
Java_com_spina_tonus_generated_SpinaKernelBridge_spinaKernelOpen(JNIEnv *env, jobject, jbyteArray cfg) {
    std::vector<uint8_t> cfgBytes = read_bytes(env, cfg);
    SpinaKernelHandle *handle = nullptr;
    SpinaBuf out{nullptr, 0, 0};
    int32_t rc = spina_kernel_open(
        cfgBytes.empty() ? nullptr : cfgBytes.data(),
        cfgBytes.size(),
        &handle,
        &out);
    if (rc != 0 || handle == nullptr) {
        if (out.ptr != nullptr) return copy_and_free(env, out);
        return make_error_json(env, rc, "spina_kernel_open failed");
    }
    // Single-shot open probe: this generated overload returns only the snapshot byte array.
    // Callers retaining a live handle MUST use `TonusKernelNative.openHandle`.
    spina_kernel_close(handle);
    return copy_and_free(env, out);
}

JNIEXPORT jlong JNICALL
Java_com_lixiaolai_tonus_core_TonusKernelNative_openHandle(JNIEnv *env, jclass, jbyteArray cfg, jobjectArray outSnap) {
    std::vector<uint8_t> cfgBytes = read_bytes(env, cfg);
    SpinaKernelHandle *handle = nullptr;
    SpinaBuf out{nullptr, 0, 0};
    int32_t rc = spina_kernel_open(
        cfgBytes.empty() ? nullptr : cfgBytes.data(),
        cfgBytes.size(),
        &handle,
        &out);
    jbyteArray snapArr = copy_and_free(env, out);
    if (env->ExceptionCheck() || snapArr == nullptr) {
        if (handle != nullptr) spina_kernel_close(handle);
        return 0L;
    }
    if (outSnap != nullptr && env->GetArrayLength(outSnap) > 0) {
        env->SetObjectArrayElement(outSnap, 0, snapArr);
        if (env->ExceptionCheck()) {
            if (handle != nullptr) spina_kernel_close(handle);
            return 0L;
        }
    }
    if (rc != 0 || handle == nullptr) {
        return 0L;
    }
    return static_cast<jlong>(reinterpret_cast<uintptr_t>(handle));
}

JNIEXPORT jbyteArray JNICALL
Java_com_spina_tonus_generated_SpinaKernelBridge_spinaKernelDispatch(
    JNIEnv *env, jobject, jlong handle, jbyteArray cmd) {
    if (handle == 0L) return make_error_json(env, 1, "null kernel handle");
    std::vector<uint8_t> cmdBytes = read_bytes(env, cmd);
    SpinaBuf out{nullptr, 0, 0};
    int32_t rc = spina_kernel_dispatch(
        reinterpret_cast<SpinaKernelHandle *>(static_cast<uintptr_t>(handle)),
        cmdBytes.empty() ? nullptr : cmdBytes.data(),
        cmdBytes.size(),
        &out);
    if (out.ptr != nullptr) return copy_and_free(env, out);
    return make_error_json(env, rc, "dispatch returned empty buffer");
}

JNIEXPORT jbyteArray JNICALL
Java_com_spina_tonus_generated_SpinaKernelBridge_spinaKernelSnapshot(JNIEnv *env, jobject, jlong handle) {
    if (handle == 0L) return make_error_json(env, 1, "null kernel handle");
    SpinaBuf out{nullptr, 0, 0};
    int32_t rc = spina_kernel_snapshot(
        reinterpret_cast<SpinaKernelHandle *>(static_cast<uintptr_t>(handle)),
        &out);
    if (out.ptr != nullptr) return copy_and_free(env, out);
    return make_error_json(env, rc, "snapshot returned empty buffer");
}

JNIEXPORT jbyteArray JNICALL
Java_com_spina_tonus_generated_SpinaKernelBridge_spinaKernelPollEffects(
    JNIEnv *env, jobject, jlong handle, jint maxItems) {
    if (handle == 0L) return make_error_json(env, 1, "null kernel handle");
    SpinaBuf out{nullptr, 0, 0};
    int32_t rc = spina_kernel_poll_effects(
        reinterpret_cast<SpinaKernelHandle *>(static_cast<uintptr_t>(handle)),
        static_cast<uint32_t>(maxItems > 0 ? maxItems : 16),
        &out);
    if (out.ptr != nullptr) return copy_and_free(env, out);
    return make_error_json(env, rc, "poll_effects returned empty buffer");
}

JNIEXPORT void JNICALL
Java_com_spina_tonus_generated_SpinaKernelBridge_spinaKernelClose(JNIEnv *, jobject, jlong handle) {
    if (handle != 0L) {
        spina_kernel_close(reinterpret_cast<SpinaKernelHandle *>(static_cast<uintptr_t>(handle)));
    }
}

JNIEXPORT void JNICALL
Java_com_spina_tonus_generated_SpinaKernelBridge_spinaBufFree(JNIEnv *, jobject, jlong ptr, jlong len, jlong cap) {
    if (ptr != 0L && cap > 0 && len <= cap) {
        SpinaBuf buf{
            reinterpret_cast<uint8_t *>(static_cast<uintptr_t>(ptr)),
            static_cast<size_t>(len),
            static_cast<size_t>(cap),
        };
        spina_buf_free(buf);
    }
}

} // extern "C"
