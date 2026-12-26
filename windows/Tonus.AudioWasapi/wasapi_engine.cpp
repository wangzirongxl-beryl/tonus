/*
 * Tonus (弦准) — Windows Low-Latency WASAPI Capture & Synth Bridge
 *
 * Calls `tonus_ffi.dll` (`bindings/include/tonus.h`) directly on a dedicated
 * MMCSS "Pro Audio" thread with zero GC/CLR hops and zero heap allocations
 * in the real-time loop.
 */

#include <atomic>
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <mutex>
#include <vector>

#ifdef _WIN32
#include <windows.h>
#include <audioclient.h>
#include <avrt.h>
#include <mmdeviceapi.h>
#endif

#include "tonus.h"

namespace {

constexpr size_t kMaxBlockFrames = 2048;

struct WasapiState {
    // Caller holds 1 ref; live worker thread holds +1 ref so handles and state stay valid
    // until both caller and worker exit even when a hung COM call outlives stop() timeout.
    std::atomic<int32_t> refs{1};
    std::mutex engine_mu;
    TonusEngine* engine = nullptr;
    std::atomic<bool> running{false};
    std::atomic<bool> start_cancelled{false};
    std::atomic<bool> capture_enabled{true};
    std::atomic<bool> capture_active{false};
    std::atomic<int32_t> capture_rc{0};
    std::atomic<uint32_t> expected_rate_hz{0};
    std::atomic<uint64_t> underruns{0};
    std::atomic<uint64_t> latest_bar{0};
    std::atomic<uint8_t> latest_beat{0};
    std::atomic<uint32_t> latest_bpm_milli{100000};
    TonusTunerFrame latest{};
#ifdef _WIN32
    HANDLE thread = nullptr;
    HANDLE stop_event = nullptr;
    HANDLE init_done = nullptr;
    std::atomic<int32_t> init_rc{-1};
#endif

    ~WasapiState() {
#ifdef _WIN32
        if (thread) {
            CloseHandle(thread);
            thread = nullptr;
        }
        if (stop_event) {
            CloseHandle(stop_event);
            stop_event = nullptr;
        }
        if (init_done) {
            CloseHandle(init_done);
            init_done = nullptr;
        }
#endif
    }
};

void release_state(WasapiState* st) {
    if (st && st->refs.fetch_sub(1, std::memory_order_acq_rel) == 1) {
        delete st;
    }
}

#ifdef _WIN32
DWORD WINAPI WasapiThreadProc(LPVOID param) {
    auto* st = static_cast<WasapiState*>(param);
    DWORD task_idx = 0;
    HANDLE mmcss = AvSetMmThreadCharacteristicsW(L"Pro Audio", &task_idx);

    CoInitializeEx(nullptr, COINIT_MULTITHREADED);

    IMMDeviceEnumerator* enumerator = nullptr;
    IMMDevice* device = nullptr;
    IMMDevice* render_device = nullptr;
    IAudioClient3* client = nullptr;
    IAudioClient* render_client_host = nullptr;
    IAudioCaptureClient* capture = nullptr;
    IAudioRenderClient* render_client = nullptr;
    WAVEFORMATEX* mix_fmt = nullptr;
    WAVEFORMATEX* render_fmt = nullptr;

    int32_t init_status = -10;
    bool started = false;
    auto is_cancelled = [&]() {
        return st->start_cancelled.load(std::memory_order_acquire)
            || !st->running.load(std::memory_order_acquire);
    };
    do {
        if (is_cancelled()) { init_status = -19; break; }
        if (FAILED(CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL,
                                    __uuidof(IMMDeviceEnumerator), reinterpret_cast<void**>(&enumerator)))) {
            init_status = -10;
            break;
        }
        if (is_cancelled()) { init_status = -19; break; }

        // Open shared-mode render output stream so synthesized guitar plucks,
        // strums, and metronome clicks play cleanly even in render-only mode.
        UINT32 render_buf_frames = 0;
        if (SUCCEEDED(enumerator->GetDefaultAudioEndpoint(eRender, eConsole, &render_device)) &&
            SUCCEEDED(render_device->Activate(__uuidof(IAudioClient), CLSCTX_ALL, nullptr,
                                              reinterpret_cast<void**>(&render_client_host))) &&
            SUCCEEDED(render_client_host->GetMixFormat(&render_fmt)) && render_fmt &&
            SUCCEEDED(render_client_host->Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 200000, 0, render_fmt, nullptr)) &&
            SUCCEEDED(render_client_host->GetBufferSize(&render_buf_frames)) &&
            SUCCEEDED(render_client_host->GetService(__uuidof(IAudioRenderClient), reinterpret_cast<void**>(&render_client)))) {
            if (FAILED(render_client_host->Start())) {
                render_client->Release();
                render_client = nullptr;
                render_client_host->Release();
                render_client_host = nullptr;
                init_status = -23;
                break;
            }
        }
        const bool initial_capture = st->capture_enabled.load(std::memory_order_acquire);
        if (!initial_capture && (!render_client || !render_client_host)) {
            init_status = -22;
            break;
        }
        if (is_cancelled()) {
            if (render_client_host) render_client_host->Stop();
            init_status = -19;
            break;
        }

        const uint32_t expected_hz = st->expected_rate_hz.load(std::memory_order_acquire);
        const uint32_t render_hz = render_fmt ? static_cast<uint32_t>(render_fmt->nSamplesPerSec) : 0;
        if (render_fmt) {
            if (render_hz != 44100 && render_hz != 48000 && render_hz != 96000) {
                if (render_client_host) render_client_host->Stop();
                init_status = -20;
                break;
            }
            if (expected_hz != 0 && render_hz != expected_hz) {
                if (render_client_host) render_client_host->Stop();
                init_status = -21;
                break;
            }
        }

        HANDLE sample_event = CreateEventW(nullptr, FALSE, FALSE, nullptr);
        if (!sample_event) {
            if (render_client_host) render_client_host->Stop();
            init_status = -15;
            break;
        }
        bool capture_running = false;
        auto open_and_start_capture = [&]() -> int32_t {
            if (capture_running) return 0;
            if (!device) {
                if (FAILED(enumerator->GetDefaultAudioEndpoint(eCapture, eCommunications, &device))) return -11;
            }
            if (!client) {
                if (FAILED(device->Activate(__uuidof(IAudioClient3), CLSCTX_ALL, nullptr,
                                            reinterpret_cast<void**>(&client)))) return -12;
                if (FAILED(client->GetMixFormat(&mix_fmt)) || !mix_fmt) return -13;
                const uint32_t actual_hz = static_cast<uint32_t>(mix_fmt->nSamplesPerSec);
                if (actual_hz != 44100 && actual_hz != 48000 && actual_hz != 96000) return -20;
                if (expected_hz != 0 && actual_hz != expected_hz) return -21;
                if (render_hz != 0 && actual_hz != render_hz) return -21;
                HRESULT init_hr = E_FAIL;
                UINT32 default_period = 0, fundamental = 0, min_period = 0, max_period = 0;
                if (SUCCEEDED(client->GetSharedModeEnginePeriod(mix_fmt, &default_period, &fundamental, &min_period, &max_period))
                    && min_period > 0) {
                    init_hr = client->InitializeSharedAudioStream(
                        AUDCLNT_STREAMFLAGS_EVENTCALLBACK, min_period, mix_fmt, nullptr);
                } else {
                    init_hr = client->Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                                                 200000, 0, mix_fmt, nullptr);
                }
                if (FAILED(init_hr)) return -14;
                if (FAILED(client->SetEventHandle(sample_event))) return -15;
                if (FAILED(client->GetService(__uuidof(IAudioCaptureClient), reinterpret_cast<void**>(&capture)))) return -16;
            }
            if (FAILED(client->Start())) return -17;
            capture_running = true;
            st->capture_active.store(true, std::memory_order_release);
            return 0;
        };
        auto stop_capture = [&]() {
            if (capture_running && client) {
                client->Stop();
            }
            capture_running = false;
            st->capture_active.store(false, std::memory_order_release);
        };

        if (initial_capture) {
            int32_t cap_rc = open_and_start_capture();
            if (cap_rc != 0) {
                st->capture_rc.store(cap_rc, std::memory_order_release);
                if (render_client_host) render_client_host->Stop();
                CloseHandle(sample_event);
                init_status = cap_rc;
                break;
            }
            st->capture_rc.store(0, std::memory_order_release);
        }

        std::vector<float> mono(kMaxBlockFrames, 0.0f);
        std::vector<float> synth(kMaxBlockFrames, 0.0f);
        const UINT32 render_channels = render_fmt ? std::max<UINT32>(1, render_fmt->nChannels) : 0;

        started = true;
        st->init_rc.store(0, std::memory_order_release);
        if (st->init_done) SetEvent(st->init_done);
        HANDLE waits[2] = {st->stop_event, sample_event};
        while (st->running.load(std::memory_order_acquire)) {
            const bool want_capture = st->capture_enabled.load(std::memory_order_acquire);
            if (want_capture && !capture_running) {
                int32_t cap_rc = open_and_start_capture();
                st->capture_rc.store(cap_rc, std::memory_order_release);
                if (cap_rc != 0) {
                    st->capture_enabled.store(false, std::memory_order_release);
                }
            } else if (!want_capture && capture_running) {
                stop_capture();
                st->capture_rc.store(0, std::memory_order_release);
            }

            DWORD w = WaitForMultipleObjects(capture_running ? 2 : 1, waits, FALSE, capture_running ? 50 : 10);
            if (w == WAIT_OBJECT_0) break;

            bool captured_any = false;
            if (capture_running && capture && mix_fmt) {
                const UINT32 channels = std::max<UINT32>(1, mix_fmt->nChannels);
                UINT32 packet_frames = 0;
                while (SUCCEEDED(capture->GetNextPacketSize(&packet_frames)) && packet_frames > 0) {
                    BYTE* data = nullptr;
                    UINT32 frames = 0;
                    DWORD flags = 0;
                    if (FAILED(capture->GetBuffer(&data, &frames, &flags, nullptr, nullptr))) break;

                    UINT32 take = std::min<UINT32>(frames, static_cast<UINT32>(kMaxBlockFrames));
                    if ((flags & AUDCLNT_BUFFERFLAGS_SILENT) != 0 || data == nullptr) {
                        std::fill_n(mono.data(), take, 0.0f);
                    } else {
                        const float* f32 = reinterpret_cast<const float*>(data);
                        for (UINT32 i = 0; i < take; ++i) {
                            float acc = 0.0f;
                            for (UINT32 c = 0; c < channels; ++c) acc += f32[i * channels + c];
                            mono[i] = acc / static_cast<float>(channels);
                        }
                    }
                    capture->ReleaseBuffer(frames);
                    captured_any = true;

                    TonusTunerFrame frame{};
                    int eng_rc = -1;
                    {
                        std::lock_guard<std::mutex> lk(st->engine_mu);
                        if (!st->engine || is_cancelled()) break;
                        eng_rc = tonus_engine_process_block(st->engine, mono.data(), take, synth.data(), &frame);
                    }
                    if (eng_rc == TONUS_OK) {
                        st->latest = frame;
                        st->latest_bar.store(frame.metro_bar_count, std::memory_order_release);
                        st->latest_beat.store(frame.metro_beat_index, std::memory_order_release);
                        st->latest_bpm_milli.store(frame.metro_bpm_milli, std::memory_order_release);
                        if (render_client && render_client_host && render_channels > 0) {
                            UINT32 padding = 0;
                            if (SUCCEEDED(render_client_host->GetCurrentPadding(&padding)) && render_buf_frames > padding) {
                                UINT32 avail = std::min<UINT32>(take, render_buf_frames - padding);
                                BYTE* rdata = nullptr;
                                if (avail > 0 && SUCCEEDED(render_client->GetBuffer(avail, &rdata)) && rdata) {
                                    float* out = reinterpret_cast<float*>(rdata);
                                    for (UINT32 i = 0; i < avail; ++i) {
                                        const float s = synth[i];
                                        for (UINT32 c = 0; c < render_channels; ++c) {
                                            out[i * render_channels + c] = s;
                                        }
                                    }
                                    render_client->ReleaseBuffer(avail, 0);
                                }
                            }
                        }
                    }
                }
            }
            if (!captured_any && !is_cancelled() && render_client && render_client_host && render_channels > 0) {
                UINT32 padding = 0;
                if (SUCCEEDED(render_client_host->GetCurrentPadding(&padding)) && render_buf_frames > padding) {
                    UINT32 avail = std::min<UINT32>(static_cast<UINT32>(kMaxBlockFrames), render_buf_frames - padding);
                    TonusTunerFrame frame{};
                    int eng_rc = -1;
                    if (avail > 0) {
                        std::lock_guard<std::mutex> lk(st->engine_mu);
                        if (!st->engine || is_cancelled()) break;
                        eng_rc = tonus_engine_process_synth_only(st->engine, synth.data(), avail, &frame);
                    }
                    if (avail > 0 && eng_rc == TONUS_OK) {
                        st->latest_bar.store(frame.metro_bar_count, std::memory_order_release);
                        st->latest_beat.store(frame.metro_beat_index, std::memory_order_release);
                        st->latest_bpm_milli.store(frame.metro_bpm_milli, std::memory_order_release);
                        BYTE* rdata = nullptr;
                        if (SUCCEEDED(render_client->GetBuffer(avail, &rdata)) && rdata) {
                            float* out = reinterpret_cast<float*>(rdata);
                            for (UINT32 i = 0; i < avail; ++i) {
                                const float s = synth[i];
                                for (UINT32 c = 0; c < render_channels; ++c) {
                                    out[i * render_channels + c] = s;
                                }
                            }
                            render_client->ReleaseBuffer(avail, 0);
                        }
                    }
                }
            }
        }
        stop_capture();
        if (render_client_host) render_client_host->Stop();
        CloseHandle(sample_event);
    } while (false);

    if (!started) {
        st->init_rc.store(init_status, std::memory_order_release);
        st->running.store(false, std::memory_order_release);
        if (st->init_done) SetEvent(st->init_done);
    }

    if (render_fmt) CoTaskMemFree(render_fmt);
    if (mix_fmt) CoTaskMemFree(mix_fmt);
    if (render_client) render_client->Release();
    if (render_client_host) render_client_host->Release();
    if (render_device) render_device->Release();
    if (capture) capture->Release();
    if (client) client->Release();
    if (device) device->Release();
    if (enumerator) enumerator->Release();
    CoUninitialize();
    if (mmcss) AvRevertMmThreadCharacteristics(mmcss);
    st->capture_active.store(false, std::memory_order_release);
    release_state(st);
    return 0;
}
#endif

} // namespace

extern "C" {

#ifdef _WIN32
#define TONUS_WASAPI_EXPORT __declspec(dllexport)
#else
#define TONUS_WASAPI_EXPORT
#endif

TONUS_WASAPI_EXPORT uint32_t tonus_wasapi_default_capture_rate(void) {
#ifdef _WIN32
    const HRESULT co_hr = CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    const bool should_uninit = SUCCEEDED(co_hr);
    uint32_t rate = 0;
    IMMDeviceEnumerator* enumerator = nullptr;
    IMMDevice* device = nullptr;
    IAudioClient* client = nullptr;
    WAVEFORMATEX* mix_fmt = nullptr;
    if (SUCCEEDED(CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL,
                                   __uuidof(IMMDeviceEnumerator), reinterpret_cast<void**>(&enumerator))) &&
        SUCCEEDED(enumerator->GetDefaultAudioEndpoint(eCapture, eCommunications, &device)) &&
        SUCCEEDED(device->Activate(__uuidof(IAudioClient), CLSCTX_ALL, nullptr,
                                   reinterpret_cast<void**>(&client))) &&
        SUCCEEDED(client->GetMixFormat(&mix_fmt)) && mix_fmt) {
        rate = static_cast<uint32_t>(mix_fmt->nSamplesPerSec);
    }
    if (mix_fmt) CoTaskMemFree(mix_fmt);
    if (client) client->Release();
    if (device) device->Release();
    if (enumerator) enumerator->Release();
    if (should_uninit) CoUninitialize();
    return rate;
#else
    return 0;
#endif
}

TONUS_WASAPI_EXPORT uint32_t tonus_wasapi_default_render_rate(void) {
#ifdef _WIN32
    const HRESULT co_hr = CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    const bool should_uninit = SUCCEEDED(co_hr);
    uint32_t rate = 0;
    IMMDeviceEnumerator* enumerator = nullptr;
    IMMDevice* device = nullptr;
    IAudioClient* client = nullptr;
    WAVEFORMATEX* mix_fmt = nullptr;
    if (SUCCEEDED(CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL,
                                   __uuidof(IMMDeviceEnumerator), reinterpret_cast<void**>(&enumerator))) &&
        SUCCEEDED(enumerator->GetDefaultAudioEndpoint(eRender, eConsole, &device)) &&
        SUCCEEDED(device->Activate(__uuidof(IAudioClient), CLSCTX_ALL, nullptr,
                                   reinterpret_cast<void**>(&client))) &&
        SUCCEEDED(client->GetMixFormat(&mix_fmt)) && mix_fmt) {
        rate = static_cast<uint32_t>(mix_fmt->nSamplesPerSec);
    }
    if (mix_fmt) CoTaskMemFree(mix_fmt);
    if (client) client->Release();
    if (device) device->Release();
    if (enumerator) enumerator->Release();
    if (should_uninit) CoUninitialize();
    return rate;
#else
    return 0;
#endif
}

TONUS_WASAPI_EXPORT void tonus_wasapi_set_capture_enabled(WasapiState* st, int enabled) {
    if (!st) return;
    if (enabled != 0) {
        if (st->capture_active.load(std::memory_order_acquire)) {
            st->capture_rc.store(0, std::memory_order_release);
        } else {
            st->capture_rc.store(1, std::memory_order_release); // pending
        }
    } else {
        st->capture_rc.store(0, std::memory_order_release);
    }
    st->capture_enabled.store(enabled != 0, std::memory_order_release);
}

TONUS_WASAPI_EXPORT int32_t tonus_wasapi_get_capture_status(WasapiState* st) {
    if (!st) return -1;
    return st->capture_rc.load(std::memory_order_acquire);
}

TONUS_WASAPI_EXPORT void tonus_wasapi_get_metro_snapshot(
    WasapiState* st,
    uint64_t* out_bar,
    uint8_t* out_beat,
    uint32_t* out_bpm_milli) {
    if (!st) return;
    if (out_bar) *out_bar = st->latest_bar.load(std::memory_order_acquire);
    if (out_beat) *out_beat = st->latest_beat.load(std::memory_order_acquire);
    if (out_bpm_milli) *out_bpm_milli = st->latest_bpm_milli.load(std::memory_order_acquire);
}

TONUS_WASAPI_EXPORT void tonus_wasapi_set_expected_rate(WasapiState* st, uint32_t expected_rate_hz) {
    if (!st) return;
    st->expected_rate_hz.store(expected_rate_hz, std::memory_order_release);
}

TONUS_WASAPI_EXPORT WasapiState* tonus_wasapi_create(TonusEngine* engine) {
    auto* st = new WasapiState();
    st->engine = engine;
    return st;
}

TONUS_WASAPI_EXPORT void tonus_wasapi_stop(WasapiState* st);

TONUS_WASAPI_EXPORT int tonus_wasapi_start(WasapiState* st) {
    if (!st || st->running.load(std::memory_order_acquire)) return -1;
    {
        std::lock_guard<std::mutex> lk(st->engine_mu);
        if (!st->engine) return -1;
    }
#ifdef _WIN32
    if (st->thread != nullptr) return -1;
    if (!st->stop_event) st->stop_event = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    if (!st->init_done) st->init_done = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    if (!st->stop_event || !st->init_done) return -2;
    ResetEvent(st->stop_event);
    ResetEvent(st->init_done);
    st->init_rc.store(-1, std::memory_order_release);
    st->start_cancelled.store(false, std::memory_order_release);
    st->running.store(true, std::memory_order_release);
    st->refs.fetch_add(1, std::memory_order_relaxed);
    st->thread = CreateThread(nullptr, 0, WasapiThreadProc, st, 0, nullptr);
    if (!st->thread) {
        st->running.store(false, std::memory_order_release);
        st->refs.fetch_sub(1, std::memory_order_acq_rel);
        return -2;
    }
    const DWORD wait_rc = WaitForSingleObject(st->init_done, 3000);
    int32_t rc = -18;
    if (wait_rc == WAIT_OBJECT_0) {
        rc = st->init_rc.load(std::memory_order_acquire);
    } else {
        st->start_cancelled.store(true, std::memory_order_release);
        st->running.store(false, std::memory_order_release);
        SetEvent(st->stop_event);
    }
    if (rc != 0) {
        tonus_wasapi_stop(st);
        return rc;
    }
    return 0;
#else
    return -3;
#endif
}

TONUS_WASAPI_EXPORT void tonus_wasapi_stop(WasapiState* st) {
    if (!st) return;
    st->start_cancelled.store(true, std::memory_order_release);
    st->running.store(false, std::memory_order_release);
#ifdef _WIN32
    if (st->stop_event) SetEvent(st->stop_event);
    if (st->thread) {
        // Bounded join keeps UI responsive; if a COM call hangs past 1500ms, refcounting
        // keeps `WasapiState` + handles alive until the worker exits, and detaching
        // `engine` under `engine_mu` guarantees `EngineFree` cannot UAF.
        if (WaitForSingleObject(st->thread, 1500) == WAIT_OBJECT_0) {
            CloseHandle(st->thread);
            st->thread = nullptr;
        }
    }
#endif
    std::lock_guard<std::mutex> lk(st->engine_mu);
    st->engine = nullptr;
}

TONUS_WASAPI_EXPORT void tonus_wasapi_destroy(WasapiState* st) {
    if (!st) return;
    tonus_wasapi_stop(st);
    release_state(st);
}

} // extern "C"
