#include <aaudio/AAudio.h>
#include <android/log.h>
#include <jni.h>

#include <algorithm>
#include <atomic>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <mutex>
#include <string>
#include <vector>

#include "tonus.h"
#include "tonus_audio_state.h"

namespace {

constexpr const char *kLogTag = "TonusAAudio";
using tonus::kMaxScratchFrames;
using tonus::kRingCapacity;

uint32_t selectSupportedSampleRate(int32_t hwRate) {
    if (hwRate >= 72000) return 96000u;
    if (hwRate <= 46000) return 44100u;
    return 48000u;
}

class TonusAudioSession {
public:
    TonusAudioSession() = default;
    ~TonusAudioSession() { stop(); }

    TonusAudioSession(const TonusAudioSession &) = delete;
    TonusAudioSession &operator=(const TonusAudioSession &) = delete;

    bool start(
        uint32_t a4MilliHz,
        uint32_t tolCentiCents,
        uint32_t chimeBlankMs,
        float noiseGateRms,
        int32_t manualStringIndex,
        int32_t instrument,
        int32_t material,
        int32_t temperament,
        int32_t accidentalPref,
        bool soundEnabled,
        bool routeIsSpeaker,
        const int32_t *stringMidis,
        int32_t numStrings,
        bool enableInput = true
    ) {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        const bool wasRunning = running_.load(std::memory_order_acquire);
        if (!wasRunning) {
            stopLocked();

            if (!openOutputStream(48000)) {
                setError("Failed to open AAudio output stream");
                stopLocked();
                return false;
            }
            const int32_t outRate = AAudioStream_getSampleRate(outputStream_);
            const uint32_t actualCoreRate = selectSupportedSampleRate(outRate > 0 ? outRate : 48000);
            coreRate_ = static_cast<double>(actualCoreRate);
            outputChannels_ = std::max(1, AAudioStream_getChannelCount(outputStream_));

            TonusEngineConfig cfg{};
            cfg.sample_rate_hz = actualCoreRate;
            cfg.max_block_frames = static_cast<uint32_t>(kMaxScratchFrames);
            cfg.a4_milli_hz = std::clamp(a4MilliHz, 415000u, 466000u);
            cfg.instrument = static_cast<uint8_t>(std::clamp(instrument, 0, 3));
            cfg.string_material = static_cast<uint8_t>(std::clamp(material, 0, 1));
            cfg.temperament = static_cast<uint8_t>(std::clamp(temperament, 0, 4));
            cfg.route_is_speaker = routeIsSpeaker ? 1u : 0u;

            TonusEngine *created = nullptr;
            if (tonus_engine_new(&cfg, &created) != TONUS_OK || !created) {
                setError("tonus_engine_new failed");
                stopLocked();
                return false;
            }
            engine_ = created;

            TonusRuntimeConfig rc{};
            rc.a4_milli_hz = cfg.a4_milli_hz;
            rc.tolerance_centi_cents = tolCentiCents;
            rc.chime_blank_ms = chimeBlankMs;
            rc.noise_gate_rms = noiseGateRms;
            rc.manual_string_index = manualStringIndex;
            rc.instrument = cfg.instrument;
            rc.string_material = cfg.string_material;
            rc.temperament = cfg.temperament;
            rc.accidental_pref = static_cast<uint8_t>(std::clamp(accidentalPref, 0, 2));
            rc.sound_enabled = soundEnabled ? 1u : 0u;
            rc.route_is_speaker = cfg.route_is_speaker;
            const int32_t nStr = std::clamp(numStrings, 0, static_cast<int32_t>(TONUS_MAX_STRINGS));
            rc.num_strings = static_cast<uint8_t>(nStr);
            for (int32_t i = 0; i < nStr; ++i) {
                rc.string_midis[i] = stringMidis[i];
            }
            tonus_engine_set_config(engine_, &rc);

            std::memset(outScratch_, 0, sizeof(outScratch_));
            clearPitchInLatestFrameLocked();

            if (AAudioStream_requestStart(outputStream_) != AAUDIO_OK) {
                setError("AAudioStream_requestStart(output) failed");
                stopLocked();
                return false;
            }
            running_.store(true, std::memory_order_release);
        }

        if (enableInput && !captureState_.isCaptureRunning()) {
            if (!startCaptureLocked()) {
                if (!wasRunning) {
                    stopLocked();
                }
                return false;
            }
        }

        clearError();
        return true;
    }

    bool startCapture() {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        if (!running_.load(std::memory_order_acquire) || !engine_) {
            setError("Cannot start capture before output engine is running");
            return false;
        }
        if (captureState_.isCaptureRunning()) {
            return true;
        }
        if (!startCaptureLocked()) {
            return false;
        }
        clearError();
        return true;
    }

    void stopCapture() {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        stopCaptureLocked();
    }

    bool isCaptureRunning() const {
        return captureState_.isCaptureRunning();
    }

    void stop() {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        stopLocked();
    }

    bool isRunning() const {
        return running_.load(std::memory_order_acquire);
    }

    uint64_t droppedFrames() const {
        return captureState_.droppedFrames();
    }

    std::string lastError() const {
        std::lock_guard<std::mutex> lock(errorMutex_);
        return lastError_;
    }

    void updateRuntime(
        uint32_t a4MilliHz,
        uint32_t tolCentiCents,
        uint32_t chimeBlankMs,
        float noiseGateRms,
        int32_t manualStringIndex,
        int32_t instrument,
        int32_t material,
        int32_t temperament,
        int32_t accidentalPref,
        bool soundEnabled,
        bool routeIsSpeaker,
        const int32_t *stringMidis,
        int32_t numStrings
    ) {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        if (!engine_) return;
        TonusRuntimeConfig rc{};
        rc.a4_milli_hz = std::clamp(a4MilliHz, 415000u, 466000u);
        rc.tolerance_centi_cents = tolCentiCents;
        rc.chime_blank_ms = chimeBlankMs;
        rc.noise_gate_rms = noiseGateRms;
        rc.manual_string_index = manualStringIndex;
        rc.instrument = static_cast<uint8_t>(std::clamp(instrument, 0, 3));
        rc.string_material = static_cast<uint8_t>(std::clamp(material, 0, 1));
        rc.temperament = static_cast<uint8_t>(std::clamp(temperament, 0, 4));
        rc.accidental_pref = static_cast<uint8_t>(std::clamp(accidentalPref, 0, 2));
        rc.sound_enabled = soundEnabled ? 1u : 0u;
        rc.route_is_speaker = routeIsSpeaker ? 1u : 0u;
        const int32_t nStr = std::clamp(numStrings, 0, static_cast<int32_t>(TONUS_MAX_STRINGS));
        rc.num_strings = static_cast<uint8_t>(nStr);
        for (int32_t i = 0; i < nStr; ++i) {
            rc.string_midis[i] = stringMidis[i];
        }
        const auto st = tonus_engine_set_config(engine_, &rc);
        if (st != TONUS_OK) {
            setError("tonus_engine_set_config failed: " + std::to_string(st));
        }
    }

    void configureMetronome(
        uint32_t bpmMilli,
        uint8_t timeSigNum,
        uint8_t timeSigDen,
        bool compound68,
        uint8_t bpmReference,
        uint8_t subdivision,
        uint8_t voice,
        uint16_t swingBps,
        const uint8_t *accents,
        int32_t accentLen,
        bool trainerEnabled,
        uint8_t trainerBarsPerStep,
        uint32_t trainerTargetBpmMilli,
        uint32_t trainerStepBpmMilli
    ) {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        if (!engine_) return;
        TonusMetroConfig mc{};
        mc.bpm_milli = std::clamp(bpmMilli, 20000u, 300000u);
        mc.time_sig_num = std::clamp<uint8_t>(timeSigNum, 1u, 16u);
        mc.time_sig_den = timeSigDen;
        mc.compound_6_8 = compound68 ? 1u : 0u;
        mc.bpm_reference = bpmReference;
        mc.subdivision = std::clamp<uint8_t>(subdivision, 1u, 4u);
        mc.voice = voice;
        mc.swing_bps = std::clamp<uint16_t>(swingBps, 5000u, 7500u);
        const int32_t copyLen = std::clamp(accentLen, 0, 16);
        for (int32_t i = 0; i < copyLen; ++i) {
            mc.accents[i] = accents[i];
        }
        mc.trainer_enabled = trainerEnabled ? 1u : 0u;
        mc.trainer_bars_per_step = trainerBarsPerStep;
        mc.trainer_target_bpm_milli = trainerTargetBpmMilli;
        mc.trainer_step_bpm_milli = trainerStepBpmMilli;
        const auto st = tonus_metro_configure(engine_, &mc);
        if (st != TONUS_OK) {
            setError("tonus_metro_configure failed: " + std::to_string(st));
        }
    }

    bool metroTransport(int32_t cmd) {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        if (!engine_) return true;
        const auto st = tonus_metro_transport(engine_, static_cast<TonusMetroCmd>(cmd));
        if (st != TONUS_OK) {
            setError("tonus_metro_transport failed: " + std::to_string(st));
            return false;
        }
        return true;
    }

    void triggerPluck(uint32_t midiOrFreqMilliHz, uint8_t material) {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        if (!engine_) return;
        tonus_engine_trigger_pluck(engine_, midiOrFreqMilliHz, material);
    }

    void triggerChuck() {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        if (!engine_) return;
        tonus_engine_trigger_chuck(engine_);
    }

    void triggerChord(
        const int32_t *midis,
        int32_t count,
        uint8_t direction,
        float velocity,
        float spreadMs,
        uint8_t material,
        bool dampPrev
    ) {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        if (!engine_ || !midis || count <= 0) return;
        tonus_engine_trigger_chord(
            engine_,
            midis,
            static_cast<size_t>(count),
            direction,
            velocity,
            spreadMs,
            material,
            dampPrev ? 1u : 0u
        );
    }

    void stopStrings(float fadeMs) {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        if (!engine_) return;
        tonus_engine_stop_strings(engine_, fadeMs);
    }

    bool configureTrainer(const TonusTrainerConfig &cfg) {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        if (!engine_) return false;
        return tonus_trainer_configure(engine_, &cfg) == TONUS_OK;
    }

    bool trainerTransport(int32_t cmd) {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        if (!engine_) return true;
        if (cmd < 0 || cmd > 2) return false;
        const auto st = tonus_trainer_transport(engine_, static_cast<uint32_t>(cmd));
        if (st != TONUS_OK) {
            setError("tonus_trainer_transport failed: " + std::to_string(st));
            return false;
        }
        return true;
    }

    TonusTrainerFrame readTrainerFrame() {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        TonusTrainerFrame tf{};
        if (!engine_) return tf;
        tonus_trainer_get_frame(engine_, &tf);
        return tf;
    }

    TonusTunerFrame readSnapshot() {
        TonusTunerFrame out{};
        if (frameLock_.test_and_set(std::memory_order_acquire)) {
            return out;
        }
        out = latestFrame_;
        frameLock_.clear(std::memory_order_release);
        return out;
    }

    bool loadSampleBank(const uint8_t *bytes, size_t len, uint8_t material) {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        if (!engine_ || !bytes || len == 0) return false;
        const auto st = tonus_engine_load_sample_bank(engine_, bytes, len, material);
        if (st != TONUS_OK) {
            setError("tonus_engine_load_sample_bank failed: " + std::to_string(st));
            return false;
        }
        return true;
    }

    bool hasSampleBank(uint8_t material) {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        if (!engine_) return false;
        return tonus_engine_has_sample_bank(engine_, material) != 0;
    }

    bool setMix(float guitarGain, float metroGain, float chimeGain) {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        if (!engine_) return false;
        TonusMixConfig cfg{};
        cfg.guitar_gain = guitarGain;
        cfg.metro_gain = metroGain;
        cfg.chime_gain = chimeGain;
        const auto st = tonus_engine_set_mix(engine_, &cfg);
        if (st != TONUS_OK) {
            setError("tonus_engine_set_mix failed: " + std::to_string(st));
            return false;
        }
        return true;
    }

    void triggerStringPluck(int32_t midi, int8_t stringIndex, float velocity, uint8_t material) {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        if (!engine_) return;
        tonus_engine_trigger_string_pluck(engine_, midi, stringIndex, velocity, material);
    }

    bool configureMetronomeAdvanced(const TonusMetroAdvancedConfig &cfg) {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        if (!engine_) return false;
        const auto st = tonus_metro_configure_advanced(engine_, &cfg);
        if (st != TONUS_OK) {
            setError("tonus_metro_configure_advanced failed: " + std::to_string(st));
            return false;
        }
        return true;
    }

    TonusDebugInfo readDebugInfo() {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        TonusDebugInfo dbg{};
        if (!engine_) return dbg;
        tonus_engine_get_debug_info(engine_, &dbg);
        return dbg;
    }

    bool setCapoDetectMode(bool enabled) {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        if (!engine_) return false;
        return tonus_capo_set_detect_mode(engine_, enabled ? 1u : 0u) == TONUS_OK;
    }

    TonusCapoEstimate readCapoEstimate() {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        TonusCapoEstimate est{};
        if (!engine_) return est;
        tonus_capo_get_estimate(engine_, &est);
        return est;
    }

    bool resetCapoDetector() {
        std::lock_guard<std::mutex> lock(lifecycleMutex_);
        if (!engine_) return false;
        return tonus_capo_reset(engine_) == TONUS_OK;
    }

private:
    void setError(const std::string &msg) {
        std::lock_guard<std::mutex> lock(errorMutex_);
        lastError_ = msg;
        __android_log_print(ANDROID_LOG_ERROR, kLogTag, "%s", msg.c_str());
    }

    void clearError() {
        std::lock_guard<std::mutex> lock(errorMutex_);
        lastError_.clear();
    }

    bool openInputStream(aaudio_input_preset_t preset) {
        AAudioStreamBuilder *builder = nullptr;
        if (AAudio_createStreamBuilder(&builder) != AAUDIO_OK || !builder) {
            return false;
        }
        AAudioStreamBuilder_setDirection(builder, AAUDIO_DIRECTION_INPUT);
        AAudioStreamBuilder_setPerformanceMode(builder, AAUDIO_PERFORMANCE_MODE_LOW_LATENCY);
        AAudioStreamBuilder_setSharingMode(builder, AAUDIO_SHARING_MODE_SHARED);
        AAudioStreamBuilder_setFormat(builder, AAUDIO_FORMAT_PCM_FLOAT);
        AAudioStreamBuilder_setChannelCount(builder, 1);
        AAudioStreamBuilder_setSampleRate(builder, 48000);
        AAudioStreamBuilder_setInputPreset(builder, preset);
        AAudioStreamBuilder_setDataCallback(builder, &TonusAudioSession::onInputData, this);
        AAudioStreamBuilder_setErrorCallback(builder, &TonusAudioSession::onStreamError, this);

        AAudioStream *stream = nullptr;
        const aaudio_result_t res = AAudioStreamBuilder_openStream(builder, &stream);
        AAudioStreamBuilder_delete(builder);
        if (res != AAUDIO_OK || !stream) {
            return false;
        }
        inputStream_ = stream;
        return true;
    }

    bool openOutputStream(int32_t sampleRate) {
        AAudioStreamBuilder *builder = nullptr;
        if (AAudio_createStreamBuilder(&builder) != AAUDIO_OK || !builder) {
            return false;
        }
        AAudioStreamBuilder_setDirection(builder, AAUDIO_DIRECTION_OUTPUT);
        AAudioStreamBuilder_setPerformanceMode(builder, AAUDIO_PERFORMANCE_MODE_LOW_LATENCY);
        AAudioStreamBuilder_setSharingMode(builder, AAUDIO_SHARING_MODE_SHARED);
        AAudioStreamBuilder_setFormat(builder, AAUDIO_FORMAT_PCM_FLOAT);
        AAudioStreamBuilder_setChannelCount(builder, 1);
        AAudioStreamBuilder_setSampleRate(builder, sampleRate);
        AAudioStreamBuilder_setUsage(builder, AAUDIO_USAGE_MEDIA);
        AAudioStreamBuilder_setDataCallback(builder, &TonusAudioSession::onOutputData, this);
        AAudioStreamBuilder_setErrorCallback(builder, &TonusAudioSession::onStreamError, this);

        AAudioStream *stream = nullptr;
        const aaudio_result_t res = AAudioStreamBuilder_openStream(builder, &stream);
        AAudioStreamBuilder_delete(builder);
        if (res != AAUDIO_OK || !stream) {
            return false;
        }
        outputStream_ = stream;
        return true;
    }

    static void clearPitchFields(TonusTunerFrame &frame) noexcept {
        frame.frequency_hz = 0.0f;
        frame.target_frequency_hz = 0.0f;
        frame.cents = 0.0f;
        frame.confidence = 0.0f;
        frame.rms = 0.0f;
        frame.db = -80.0f;
        frame.detected_midi = 0;
        frame.matched_string_index = -1;
        frame.signal_state = 0;
        frame.direction = 0;
        frame.in_tune = 0;
        frame.chime_triggered = 0;
        frame.mic_blank_active = 0;
        frame.decay_frozen = 0;
    }

    void clearPitchInLatestFrameLocked() {
        while (frameLock_.test_and_set(std::memory_order_acquire)) {}
        clearPitchFields(latestFrame_);
        frameLock_.clear(std::memory_order_release);
    }

    bool startCaptureLocked() {
        if (!stopCaptureLocked()) {
            setError("Previous capture teardown has not been acknowledged by render thread");
            return false;
        }
        if (!openInputStream(AAUDIO_INPUT_PRESET_UNPROCESSED)) {
            if (!openInputStream(AAUDIO_INPUT_PRESET_VOICE_RECOGNITION)) {
                setError("Failed to open AAudio input stream (Unprocessed & VoiceRecognition)");
                return false;
            }
        }
        const int32_t inRate = AAudioStream_getSampleRate(inputStream_);
        const int32_t inChannels = std::max(1, AAudioStream_getChannelCount(inputStream_));
        inputRate_ = inRate > 0 ? static_cast<double>(inRate) : coreRate_;
        inputChannels_ = inChannels;
        if (!captureState_.prepareStartCapture()) {
            setError("Capture ring state not ready for start");
            AAudioStream_close(inputStream_);
            inputStream_ = nullptr;
            return false;
        }

        if (AAudioStream_requestStart(inputStream_) != AAUDIO_OK) {
            setError("AAudioStream_requestStart(input) failed");
            stopCaptureLocked();
            return false;
        }
        return true;
    }

    bool stopCaptureLocked() {
        if (inputStream_) {
            AAudioStream_requestStop(inputStream_);
            AAudioStream_close(inputStream_);
            inputStream_ = nullptr;
        }
        const bool outRunning = running_.load(std::memory_order_acquire) && outputStream_ != nullptr;
        const bool ok = captureState_.requestStopCapture(outRunning, [this]() {
            return running_.load(std::memory_order_acquire) && outputStream_ != nullptr &&
                   AAudioStream_getState(outputStream_) == AAUDIO_STREAM_STATE_STARTED;
        });
        clearPitchInLatestFrameLocked();
        return ok;
    }

    void stopLocked() {
        running_.store(false, std::memory_order_release);
        if (inputStream_) {
            AAudioStream_requestStop(inputStream_);
            AAudioStream_close(inputStream_);
            inputStream_ = nullptr;
        }
        if (outputStream_) {
            AAudioStream_requestStop(outputStream_);
            AAudioStream_close(outputStream_);
            outputStream_ = nullptr;
        }
        (void)captureState_.requestStopCapture(false);
        if (engine_) {
            tonus_engine_free(engine_);
            engine_ = nullptr;
        }
        clearPitchInLatestFrameLocked();
    }

    // ZERO JVM / ZERO JNI / ZERO heap allocations / ZERO blocking locks on RT input callback.
    static aaudio_data_callback_result_t onInputData(
        AAudioStream * /*stream*/,
        void *userData,
        void *audioData,
        int32_t numFrames
    ) noexcept {
        auto *self = static_cast<TonusAudioSession *>(userData);
        if (!self || !audioData || numFrames <= 0) {
            return AAUDIO_CALLBACK_RESULT_CONTINUE;
        }
        const auto scope = self->captureState_.beginInputCallback();
        if (!scope.active) {
            return AAUDIO_CALLBACK_RESULT_CONTINUE;
        }
        const auto *samples = static_cast<const float *>(audioData);
        self->captureState_.pushInputFrames(
            scope,
            samples,
            numFrames,
            self->inputChannels_,
            self->inputRate_,
            self->coreRate_
        );
        self->captureState_.endInputCallback(scope);
        return AAUDIO_CALLBACK_RESULT_CONTINUE;
    }

    // ZERO JVM / ZERO JNI / ZERO heap allocations / ZERO blocking locks on RT output callback.
    static aaudio_data_callback_result_t onOutputData(
        AAudioStream * /*stream*/,
        void *userData,
        void *audioData,
        int32_t numFrames
    ) noexcept {
        auto *self = static_cast<TonusAudioSession *>(userData);
        if (!audioData || numFrames <= 0) {
            return AAUDIO_CALLBACK_RESULT_CONTINUE;
        }
        auto *out = static_cast<float *>(audioData);
        const int32_t ch = self ? self->outputChannels_ : 1;
        if (!self || !self->engine_) {
            std::memset(out, 0, static_cast<size_t>(numFrames) * static_cast<size_t>(ch) * sizeof(float));
            return AAUDIO_CALLBACK_RESULT_CONTINUE;
        }

        auto scope = self->captureState_.beginOutputCallback();
        TonusTunerFrame frame{};
        bool gotFrame = false;
        int32_t offset = 0;
        while (offset < numFrames) {
            const size_t chunk = std::min(static_cast<size_t>(numFrames - offset), kMaxScratchFrames);
            TonusStatus st = TONUS_OK;
            float *micChunk = self->captureState_.popScratchChunk(scope, chunk);
            if (micChunk) {
                st = tonus_engine_process_block(
                    self->engine_,
                    micChunk,
                    chunk,
                    self->outScratch_,
                    &frame
                );
            } else {
                // Output-only or capture underrun: advance synth/metronome without zero-padding mic DSP state.
                st = tonus_engine_process_synth_only(
                    self->engine_,
                    self->outScratch_,
                    chunk,
                    &frame
                );
                if (!scope.captureActive) {
                    clearPitchFields(frame);
                }
            }
            if (st == TONUS_OK) {
                gotFrame = true;
                for (size_t i = 0; i < chunk; ++i) {
                    const float s = self->outScratch_[i];
                    for (int32_t c = 0; c < ch; ++c) {
                        out[(static_cast<size_t>(offset) + i) * static_cast<size_t>(ch) + static_cast<size_t>(c)] = s;
                    }
                }
            } else {
                for (size_t i = 0; i < chunk; ++i) {
                    for (int32_t c = 0; c < ch; ++c) {
                        out[(static_cast<size_t>(offset) + i) * static_cast<size_t>(ch) + static_cast<size_t>(c)] = 0.0f;
                    }
                }
            }
            offset += static_cast<int32_t>(chunk);
        }

        bool didReset = false;
        const bool publishPitch = self->captureState_.finishOutputCallback(scope, &didReset);
        if (gotFrame) {
            if (!publishPitch) {
                clearPitchFields(frame);
            }
            if (!self->frameLock_.test_and_set(std::memory_order_acquire)) {
                self->latestFrame_ = frame;
                self->frameLock_.clear(std::memory_order_release);
            }
        } else if (didReset && !self->frameLock_.test_and_set(std::memory_order_acquire)) {
            clearPitchFields(self->latestFrame_);
            self->frameLock_.clear(std::memory_order_release);
        }
        return AAUDIO_CALLBACK_RESULT_CONTINUE;
    }

    static void onStreamError(
        AAudioStream *stream,
        void *userData,
        aaudio_result_t error
    ) noexcept {
        auto *self = static_cast<TonusAudioSession *>(userData);
        if (!self) return;
        __android_log_print(ANDROID_LOG_WARN, kLogTag, "AAudio stream error: %d", error);
        if (stream && stream == self->inputStream_) {
            self->captureState_.markInputDisconnected();
        } else {
            self->captureState_.markInputDisconnected();
            self->running_.store(false, std::memory_order_release);
        }
    }

    mutable std::mutex lifecycleMutex_;
    mutable std::mutex errorMutex_;
    std::string lastError_;

    AAudioStream *inputStream_{nullptr};
    AAudioStream *outputStream_{nullptr};
    TonusEngine *engine_{nullptr};
    std::atomic<bool> running_{false};
    tonus::CaptureRingState captureState_{};

    double inputRate_{48000.0};
    double coreRate_{48000.0};
    int32_t inputChannels_{1};
    int32_t outputChannels_{1};
    float outScratch_[kMaxScratchFrames]{};

    std::atomic_flag frameLock_ = ATOMIC_FLAG_INIT;
    TonusTunerFrame latestFrame_{};
};

TonusAudioSession gSession;

} // namespace

extern "C" {

JNIEXPORT jint JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_abiVersion(JNIEnv *, jclass) {
    return static_cast<jint>(tonus_abi_version());
}

JNIEXPORT jboolean JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_startAudio(
    JNIEnv *env,
    jclass,
    jint a4MilliHz,
    jint tolCentiCents,
    jint chimeBlankMs,
    jfloat noiseGateRms,
    jint manualStringIndex,
    jint instrument,
    jint material,
    jint temperament,
    jint accidentalPref,
    jboolean soundEnabled,
    jboolean routeIsSpeaker,
    jintArray stringMidis
) {
    std::vector<int32_t> midis;
    if (stringMidis) {
        const jsize len = env->GetArrayLength(stringMidis);
        midis.resize(static_cast<size_t>(std::max(0, len)));
        if (len > 0) {
            env->GetIntArrayRegion(stringMidis, 0, len, midis.data());
        }
    }
    return gSession.start(
        static_cast<uint32_t>(a4MilliHz),
        static_cast<uint32_t>(tolCentiCents),
        static_cast<uint32_t>(chimeBlankMs),
        noiseGateRms,
        manualStringIndex,
        instrument,
        material,
        temperament,
        accidentalPref,
        soundEnabled == JNI_TRUE,
        routeIsSpeaker == JNI_TRUE,
        midis.data(),
        static_cast<int32_t>(midis.size())
    ) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jboolean JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_startOutputAudio(
    JNIEnv *env,
    jclass,
    jint a4MilliHz,
    jint tolCentiCents,
    jint chimeBlankMs,
    jfloat noiseGateRms,
    jint manualStringIndex,
    jint instrument,
    jint material,
    jint temperament,
    jint accidentalPref,
    jboolean soundEnabled,
    jboolean routeIsSpeaker,
    jintArray stringMidis
) {
    std::vector<int32_t> midis;
    if (stringMidis) {
        const jsize len = env->GetArrayLength(stringMidis);
        midis.resize(static_cast<size_t>(std::max(0, len)));
        if (len > 0) {
            env->GetIntArrayRegion(stringMidis, 0, len, midis.data());
        }
    }
    return gSession.start(
        static_cast<uint32_t>(a4MilliHz),
        static_cast<uint32_t>(tolCentiCents),
        static_cast<uint32_t>(chimeBlankMs),
        noiseGateRms,
        manualStringIndex,
        instrument,
        material,
        temperament,
        accidentalPref,
        soundEnabled == JNI_TRUE,
        routeIsSpeaker == JNI_TRUE,
        midis.data(),
        static_cast<int32_t>(midis.size()),
        false
    ) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jboolean JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_startCapture(JNIEnv *, jclass) {
    return gSession.startCapture() ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT void JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_stopCapture(JNIEnv *, jclass) {
    gSession.stopCapture();
}

JNIEXPORT jboolean JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_isCaptureRunning(JNIEnv *, jclass) {
    return gSession.isCaptureRunning() ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT void JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_stopAudio(JNIEnv *, jclass) {
    gSession.stop();
}

JNIEXPORT jboolean JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_isRunning(JNIEnv *, jclass) {
    return gSession.isRunning() ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jstring JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_lastError(JNIEnv *env, jclass) {
    const std::string err = gSession.lastError();
    return env->NewStringUTF(err.c_str());
}

JNIEXPORT void JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_updateRuntime(
    JNIEnv *env,
    jclass,
    jint a4MilliHz,
    jint tolCentiCents,
    jint chimeBlankMs,
    jfloat noiseGateRms,
    jint manualStringIndex,
    jint instrument,
    jint material,
    jint temperament,
    jint accidentalPref,
    jboolean soundEnabled,
    jboolean routeIsSpeaker,
    jintArray stringMidis
) {
    std::vector<int32_t> midis;
    if (stringMidis) {
        const jsize len = env->GetArrayLength(stringMidis);
        midis.resize(static_cast<size_t>(std::max(0, len)));
        if (len > 0) {
            env->GetIntArrayRegion(stringMidis, 0, len, midis.data());
        }
    }
    gSession.updateRuntime(
        static_cast<uint32_t>(a4MilliHz),
        static_cast<uint32_t>(tolCentiCents),
        static_cast<uint32_t>(chimeBlankMs),
        noiseGateRms,
        manualStringIndex,
        instrument,
        material,
        temperament,
        accidentalPref,
        soundEnabled == JNI_TRUE,
        routeIsSpeaker == JNI_TRUE,
        midis.data(),
        static_cast<int32_t>(midis.size())
    );
}

JNIEXPORT void JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_configureMetronome(
    JNIEnv *env,
    jclass,
    jint bpmMilli,
    jint timeSigNum,
    jint timeSigDen,
    jboolean compound68,
    jint bpmReference,
    jint subdivision,
    jint voice,
    jint swingBps,
    jbyteArray accents,
    jboolean trainerEnabled,
    jint trainerBarsPerStep,
    jint trainerTargetBpmMilli,
    jint trainerStepBpmMilli
) {
    std::vector<uint8_t> acc;
    if (accents) {
        const jsize len = env->GetArrayLength(accents);
        acc.resize(static_cast<size_t>(std::max(0, len)));
        if (len > 0) {
            env->GetByteArrayRegion(accents, 0, len, reinterpret_cast<jbyte *>(acc.data()));
        }
    }
    gSession.configureMetronome(
        static_cast<uint32_t>(bpmMilli),
        static_cast<uint8_t>(timeSigNum),
        static_cast<uint8_t>(timeSigDen),
        compound68 == JNI_TRUE,
        static_cast<uint8_t>(bpmReference),
        static_cast<uint8_t>(subdivision),
        static_cast<uint8_t>(voice),
        static_cast<uint16_t>(swingBps),
        acc.data(),
        static_cast<int32_t>(acc.size()),
        trainerEnabled == JNI_TRUE,
        static_cast<uint8_t>(trainerBarsPerStep),
        static_cast<uint32_t>(trainerTargetBpmMilli),
        static_cast<uint32_t>(trainerStepBpmMilli)
    );
}

JNIEXPORT jboolean JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_metroTransport(JNIEnv *, jclass, jint cmd) {
    return gSession.metroTransport(cmd) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT void JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_triggerPluck(JNIEnv *, jclass, jint midiOrFreqMilliHz, jint material) {
    gSession.triggerPluck(static_cast<uint32_t>(std::max(0, midiOrFreqMilliHz)), static_cast<uint8_t>(material));
}

JNIEXPORT void JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_triggerChuck(JNIEnv *, jclass) {
    gSession.triggerChuck();
}

JNIEXPORT void JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_triggerChord(
    JNIEnv *env,
    jclass,
    jintArray midisArr,
    jint direction,
    jfloat velocity,
    jfloat spreadMs,
    jint material,
    jboolean dampPrev
) {
    if (!midisArr) return;
    const jsize len = env->GetArrayLength(midisArr);
    if (len <= 0) return;
    std::vector<int32_t> midis(static_cast<size_t>(len));
    env->GetIntArrayRegion(midisArr, 0, len, midis.data());
    gSession.triggerChord(
        midis.data(),
        static_cast<int32_t>(len),
        static_cast<uint8_t>(std::clamp(direction, 0, 4)),
        velocity,
        spreadMs,
        static_cast<uint8_t>(std::clamp(material, 0, 1)),
        dampPrev == JNI_TRUE
    );
}

JNIEXPORT void JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_stopStrings(JNIEnv *, jclass, jfloat fadeMs) {
    gSession.stopStrings(fadeMs);
}

JNIEXPORT jboolean JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_configureTrainer(
    JNIEnv *env,
    jclass,
    jint mode,
    jint patternIndex,
    jint chordCount,
    jint beatsPerChord,
    jint countInBars,
    jint speedPct,
    jint clickMix,
    jint material,
    jboolean micCheckEnabled,
    jint baseBpmMilli,
    jboolean rampEnabled,
    jint rampBarsPerStep,
    jint rampTargetBpmMilli,
    jint rampStepBpmMilli,
    jint swingBps,
    jintArray slotMidisFlat,
    jintArray slotFretsFlat,
    jintArray slotNumStrings,
    jintArray slotRootPcs,
    jintArray slotBassPcs,
    jintArray slotPrimaryBass,
    jintArray slotAltBass,
    jintArray slotLowestBass,
    jintArray slotBeats
) {
    TonusTrainerConfig cfg{};
    cfg.mode = static_cast<uint8_t>(std::clamp(mode, 0, 3));
    cfg.pattern_index = static_cast<uint16_t>(std::max(0, patternIndex));
    cfg.chord_count = static_cast<uint8_t>(std::clamp(chordCount, 1, 8));
    cfg.beats_per_chord = static_cast<uint8_t>(std::clamp(beatsPerChord, 1, 16));
    cfg.count_in_bars = static_cast<uint8_t>(std::clamp(countInBars, 0, 2));
    cfg.speed_pct = static_cast<uint8_t>(std::clamp(speedPct, 50, 100));
    cfg.click_mix = static_cast<uint8_t>(std::clamp(clickMix, 0, 2));
    cfg.material = static_cast<uint8_t>(std::clamp(material, 0, 1));
    cfg.mic_check_enabled = micCheckEnabled == JNI_TRUE ? 1u : 0u;
    cfg.base_bpm_milli = static_cast<uint32_t>(std::clamp(baseBpmMilli, 20000, 300000));
    cfg.ramp_enabled = rampEnabled == JNI_TRUE ? 1u : 0u;
    cfg.ramp_bars_per_step = static_cast<uint8_t>(std::clamp(rampBarsPerStep, 1, 64));
    cfg.ramp_target_bpm_milli = static_cast<uint32_t>(std::clamp(rampTargetBpmMilli, 20000, 300000));
    cfg.ramp_step_bpm_milli = static_cast<uint32_t>(std::clamp(rampStepBpmMilli, 500, 20000));
    cfg.swing_bps = static_cast<uint16_t>(std::clamp(swingBps, 5000, 7500));

    auto copyInts = [&](jintArray arr, std::vector<int32_t> &dst) {
        if (!arr) return;
        const jsize n = env->GetArrayLength(arr);
        if (n <= 0) return;
        dst.resize(static_cast<size_t>(n));
        env->GetIntArrayRegion(arr, 0, n, dst.data());
    };
    std::vector<int32_t> vMidis, vFrets, vNs, vRoot, vBass, vPb, vAb, vLow, vBeats;
    copyInts(slotMidisFlat, vMidis);
    copyInts(slotFretsFlat, vFrets);
    copyInts(slotNumStrings, vNs);
    copyInts(slotRootPcs, vRoot);
    copyInts(slotBassPcs, vBass);
    copyInts(slotPrimaryBass, vPb);
    copyInts(slotAltBass, vAb);
    copyInts(slotLowestBass, vLow);
    copyInts(slotBeats, vBeats);

    for (size_t si = 0; si < 8; ++si) {
        auto &slot = cfg.slots[si];
        for (size_t k = 0; k < 8; ++k) {
            const size_t idx = si * 8 + k;
            slot.open_midis[k] = idx < vMidis.size() ? vMidis[idx] : 0;
            slot.frets[k] = static_cast<int8_t>(idx < vFrets.size() ? vFrets[idx] : -1);
        }
        slot.num_strings = static_cast<uint8_t>(si < vNs.size() ? std::clamp(vNs[si], 1, 8) : 6);
        slot.root_pc = static_cast<uint8_t>(si < vRoot.size() ? std::clamp(vRoot[si], 0, 11) : 0);
        slot.bass_pc = static_cast<int8_t>(si < vBass.size() ? std::clamp(vBass[si], -1, 11) : -1);
        slot.primary_bass_string = static_cast<uint8_t>(si < vPb.size() ? std::clamp(vPb[si], 0, 7) : 0);
        slot.alt_bass_string = static_cast<uint8_t>(si < vAb.size() ? std::clamp(vAb[si], 0, 7) : 0);
        slot.lowest_bass_string = static_cast<uint8_t>(si < vLow.size() ? std::clamp(vLow[si], 0, 7) : 0);
        slot.beats = static_cast<uint8_t>(si < vBeats.size() ? std::clamp(vBeats[si], 0, 64) : 0);
    }
    return gSession.configureTrainer(cfg) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jboolean JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_trainerTransport(JNIEnv *, jclass, jint cmd) {
    return gSession.trainerTransport(cmd) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jintArray JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_readTrainerFrame(JNIEnv *env, jclass) {
    const TonusTrainerFrame tf = gSession.readTrainerFrame();
    jint vals[14] = {
        static_cast<jint>(tf.playing),
        static_cast<jint>(tf.in_count_in),
        static_cast<jint>(tf.count_in_beats_left),
        static_cast<jint>(tf.active_chord_slot),
        static_cast<jint>(tf.next_chord_slot),
        static_cast<jint>(tf.beats_until_change),
        static_cast<jint>(tf.active_finger_mask),
        static_cast<jint>(tf.active_action),
        static_cast<jint>(tf.active_step),
        static_cast<jint>(tf.plucked_string_mask),
        static_cast<jint>(tf.mic_match_score_q8),
        static_cast<jint>(tf.practice_bar),
        static_cast<jint>(tf.current_bpm_milli),
        static_cast<jint>(tf.last_onset_err_ms),
    };
    jintArray arr = env->NewIntArray(14);
    if (arr) {
        env->SetIntArrayRegion(arr, 0, 14, vals);
    }
    return arr;
}

JNIEXPORT jdoubleArray JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_readSnapshot(JNIEnv *env, jclass) {
    const TonusTunerFrame f = gSession.readSnapshot();
    jdouble vals[18] = {
        static_cast<double>(f.frame_index),
        static_cast<double>(f.frequency_hz),
        static_cast<double>(f.target_frequency_hz),
        static_cast<double>(f.cents),
        static_cast<double>(f.confidence),
        static_cast<double>(f.rms),
        static_cast<double>(f.db),
        static_cast<double>(f.detected_midi),
        static_cast<double>(f.matched_string_index),
        static_cast<double>(f.signal_state),
        static_cast<double>(f.direction),
        static_cast<double>(f.in_tune),
        static_cast<double>(f.chime_triggered),
        static_cast<double>(f.mic_blank_active),
        static_cast<double>(f.decay_frozen),
        static_cast<double>(f.metro_beat_index),
        static_cast<double>(f.metro_bar_count),
        static_cast<double>(f.metro_bpm_milli),
    };
    jdoubleArray arr = env->NewDoubleArray(18);
    if (arr) {
        env->SetDoubleArrayRegion(arr, 0, 18, vals);
    }
    return arr;
}

JNIEXPORT jstring JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_spellNote(
    JNIEnv *env,
    jclass,
    jint midi,
    jint keySigFifths,
    jint accidentalPref,
    jboolean tuningIsFlat
) {
    TonusSpellContext ctx{};
    ctx.key_signature_fifths = keySigFifths;
    ctx.accidental_pref = static_cast<uint8_t>(std::clamp(accidentalPref, 0, 2));
    ctx.tuning_is_flat = tuningIsFlat == JNI_TRUE ? 1u : 0u;
    char buf[16] = {0};
    if (tonus_theory_spell_note(midi, &ctx, buf, sizeof(buf)) != TONUS_OK) {
        return env->NewStringUTF("?");
    }
    return env->NewStringUTF(buf);
}

JNIEXPORT jintArray JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_solveChordsFlat(
    JNIEnv *env,
    jclass,
    jint rootPc,
    jint quality,
    jint capoFret,
    jint maxStretch,
    jintArray openMidis
) {
    TonusChordQuery q{};
    q.root_pc = static_cast<uint8_t>(std::clamp(rootPc, 0, 11));
    q.quality = static_cast<uint8_t>(std::clamp(quality, 0, 6));
    q.capo_fret = static_cast<uint8_t>(std::clamp(capoFret, 0, 12));
    q.max_stretch = static_cast<uint8_t>(std::clamp(maxStretch, 1, 6));
    if (openMidis) {
        const jsize len = std::min<jsize>(env->GetArrayLength(openMidis), static_cast<jsize>(TONUS_MAX_CHORD_STRINGS));
        q.num_strings = static_cast<uint8_t>(len);
        if (len > 0) {
            env->GetIntArrayRegion(openMidis, 0, len, q.open_midis);
        }
    }
    constexpr size_t kMaxOut = 12;
    TonusChordVoicing results[kMaxOut]{};
    size_t count = 0;
    if (tonus_theory_solve_chords(&q, results, kMaxOut, &count) != TONUS_OK || count == 0) {
        return env->NewIntArray(0);
    }
    // 14 ints per voicing: [baseFret, barreFret, barreFrom, barreTo, numStrings, rankScore, f0..f7]
    constexpr size_t kStride = 14;
    std::vector<jint> flat(count * kStride);
    for (size_t i = 0; i < count; ++i) {
        const auto &v = results[i];
        flat[i * kStride + 0] = v.base_fret;
        flat[i * kStride + 1] = v.barre_fret;
        flat[i * kStride + 2] = v.barre_from_string;
        flat[i * kStride + 3] = v.barre_to_string;
        flat[i * kStride + 4] = v.num_strings;
        flat[i * kStride + 5] = static_cast<jint>(v.rank_score);
        for (size_t s = 0; s < TONUS_MAX_CHORD_STRINGS; ++s) {
            flat[i * kStride + 6 + s] = v.frets[s];
        }
    }
    jintArray out = env->NewIntArray(static_cast<jsize>(flat.size()));
    if (out) {
        env->SetIntArrayRegion(out, 0, static_cast<jsize>(flat.size()), flat.data());
    }
    return out;
}

JNIEXPORT jstring JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_migrateStoreJson(JNIEnv *env, jclass, jstring inJson) {
    if (!inJson) return env->NewStringUTF("");
    const char *raw = env->GetStringUTFChars(inJson, nullptr);
    if (!raw) return env->NewStringUTF("");
    char *outPtr = nullptr;
    size_t outLen = 0;
    const TonusStatus st = tonus_store_migrate_json(raw, &outPtr, &outLen);
    env->ReleaseStringUTFChars(inJson, raw);
    if (st != TONUS_OK || !outPtr) {
        return env->NewStringUTF("");
    }
    std::string migrated(outPtr, outLen);
    tonus_string_free(outPtr, outLen);
    return env->NewStringUTF(migrated.c_str());
}

JNIEXPORT jboolean JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_loadSampleBank(JNIEnv *env, jclass, jbyteArray bytesArr, jint material) {
    if (!bytesArr) return JNI_FALSE;
    const jsize len = env->GetArrayLength(bytesArr);
    if (len <= 0) return JNI_FALSE;
    std::vector<uint8_t> buf(static_cast<size_t>(len));
    env->GetByteArrayRegion(bytesArr, 0, len, reinterpret_cast<jbyte *>(buf.data()));
    return gSession.loadSampleBank(buf.data(), buf.size(), static_cast<uint8_t>(std::clamp(material, 0, 1))) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jboolean JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_hasSampleBank(JNIEnv *, jclass, jint material) {
    return gSession.hasSampleBank(static_cast<uint8_t>(std::clamp(material, 0, 1))) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jboolean JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_setMix(JNIEnv *, jclass, jfloat guitarGain, jfloat metroGain, jfloat chimeGain) {
    return gSession.setMix(guitarGain, metroGain, chimeGain) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT void JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_triggerStringPluck(JNIEnv *, jclass, jint midi, jint stringIndex, jfloat velocity, jint material) {
    gSession.triggerStringPluck(
        midi,
        static_cast<int8_t>(std::clamp(stringIndex, -1, 15)),
        velocity,
        static_cast<uint8_t>(std::clamp(material, 0, 1))
    );
}

JNIEXPORT jboolean JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_metroConfigureAdvanced(
    JNIEnv *env,
    jclass,
    jboolean enabled,
    jint beatCount,
    jbyteArray beatWeights,
    jbyteArray beatSubdivisions,
    jbyteArray beatSubMasks,
    jbyteArray beatAccents,
    jint subAccentLevel,
    jboolean polyEnabled,
    jint polyPulses,
    jint polySpanBeats,
    jint polyVoice,
    jint gapPlayBars,
    jint gapMuteBars
) {
    TonusMetroAdvancedConfig cfg{};
    cfg.enabled = enabled == JNI_TRUE ? 1u : 0u;
    cfg.beat_count = static_cast<uint8_t>(std::clamp(beatCount, 1, 16));
    cfg.sub_accent_level = static_cast<uint8_t>(std::clamp(subAccentLevel, 0, 1));
    cfg.poly_enabled = polyEnabled == JNI_TRUE ? 1u : 0u;
    cfg.poly_pulses = static_cast<uint8_t>(std::clamp(polyPulses, 1, 12));
    cfg.poly_span_beats = static_cast<uint8_t>(std::clamp(polySpanBeats, 0, 16));
    cfg.poly_voice = static_cast<uint8_t>(std::clamp(polyVoice, 0, 3));
    cfg.gap_play_bars = static_cast<uint8_t>(std::clamp(gapPlayBars, 0, 16));
    cfg.gap_mute_bars = static_cast<uint8_t>(std::clamp(gapMuteBars, 0, 8));
    for (size_t i = 0; i < 16; ++i) {
        cfg.beat_weights[i] = 1u;
        cfg.beat_subdivisions[i] = 1u;
        cfg.beat_sub_masks[i] = 0x3Fu;
        cfg.beat_accents[i] = (i == 0) ? 2u : 1u;
    }
    auto copyBytes = [&](jbyteArray src, uint8_t dst[16]) {
        if (!src) return;
        const jsize n = std::min<jsize>(env->GetArrayLength(src), 16);
        if (n > 0) env->GetByteArrayRegion(src, 0, n, reinterpret_cast<jbyte *>(dst));
    };
    copyBytes(beatWeights, cfg.beat_weights);
    copyBytes(beatSubdivisions, cfg.beat_subdivisions);
    copyBytes(beatSubMasks, cfg.beat_sub_masks);
    copyBytes(beatAccents, cfg.beat_accents);
    return gSession.configureMetronomeAdvanced(cfg) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jdoubleArray JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_getDebugInfo(JNIEnv *env, jclass) {
    const TonusDebugInfo dbg = gSession.readDebugInfo();
    jdouble vals[10] = {
        static_cast<double>(dbg.raw_hz),
        static_cast<double>(dbg.smoothed_hz),
        static_cast<double>(dbg.raw_confidence),
        static_cast<double>(dbg.env_fast_rms),
        static_cast<double>(dbg.env_slow_rms),
        static_cast<double>(dbg.noise_floor_rms),
        static_cast<double>(dbg.inharmonicity_b),
        static_cast<double>(dbg.gate_state),
        static_cast<double>(dbg.reject_reason),
        static_cast<double>(dbg.hop_ran),
    };
    jdoubleArray arr = env->NewDoubleArray(10);
    if (arr) env->SetDoubleArrayRegion(arr, 0, 10, vals);
    return arr;
}

JNIEXPORT jintArray JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_queryChordsFlat(JNIEnv *env, jclass, jint instrument, jint rootPc, jint quality, jint bassPc) {
    constexpr size_t kMaxOut = 16;
    TonusLibraryChord items[kMaxOut]{};
    size_t count = 0;
    if (tonus_theory_query_chords(
            static_cast<uint8_t>(std::clamp(instrument, 0, 2)),
            static_cast<uint8_t>(std::clamp(rootPc, 0, 11)),
            static_cast<uint8_t>(std::clamp(quality, 0, 12)),
            static_cast<int8_t>(std::clamp(bassPc, -1, 11)),
            items,
            kMaxOut,
            &count) != TONUS_OK || count == 0) {
        return env->NewIntArray(0);
    }
    // 16 ints per chord: [style, caged, numStrings, baseFret, barreFret, barreFrom, barreTo, difficulty, f0..f7]
    constexpr size_t kStride = 16;
    std::vector<jint> flat(count * kStride);
    for (size_t i = 0; i < count; ++i) {
        const auto &c = items[i];
        flat[i * kStride + 0] = c.style;
        flat[i * kStride + 1] = c.caged;
        flat[i * kStride + 2] = c.num_strings;
        flat[i * kStride + 3] = c.base_fret;
        flat[i * kStride + 4] = c.barre_fret;
        flat[i * kStride + 5] = c.barre_from_string;
        flat[i * kStride + 6] = c.barre_to_string;
        flat[i * kStride + 7] = c.difficulty;
        for (size_t s = 0; s < 8; ++s) {
            flat[i * kStride + 8 + s] = c.frets[s];
        }
    }
    jintArray out = env->NewIntArray(static_cast<jsize>(flat.size()));
    if (out) env->SetIntArrayRegion(out, 0, static_cast<jsize>(flat.size()), flat.data());
    return out;
}

JNIEXPORT jint JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_patternCount(JNIEnv *, jclass) {
    return static_cast<jint>(tonus_theory_pattern_count());
}

JNIEXPORT jstring JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_getPatternIdAndTitle(JNIEnv *env, jclass, jint index) {
    if (index < 0) return env->NewStringUTF("");
    TonusPatternInfo info{};
    if (tonus_theory_get_pattern(static_cast<size_t>(index), &info) != TONUS_OK) {
        return env->NewStringUTF("");
    }
    char out[96] = {0};
    std::snprintf(out, sizeof(out), "%s|%s", info.id, info.title);
    return env->NewStringUTF(out);
}

JNIEXPORT jstring JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_progressionJson(JNIEnv *env, jclass) {
    char *outPtr = nullptr;
    size_t outLen = 0;
    if (tonus_theory_progression_json(&outPtr, &outLen) != TONUS_OK || !outPtr) {
        return env->NewStringUTF("{}");
    }
    std::string json(outPtr, outLen);
    tonus_string_free(outPtr, outLen);
    return env->NewStringUTF(json.c_str());
}

JNIEXPORT jboolean JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_capoSetDetectMode(JNIEnv *, jclass, jboolean enabled) {
    return gSession.setCapoDetectMode(enabled == JNI_TRUE) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jintArray JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_capoGetEstimate(JNIEnv *env, jclass) {
    const TonusCapoEstimate est = gSession.readCapoEstimate();
    jint vals[11] = {
        static_cast<jint>(est.state),
        static_cast<jint>(est.estimated_capo),
        static_cast<jint>(est.runner_up_capo),
        static_cast<jint>(est.matched_count),
        static_cast<jint>(est.unmatched_count),
        static_cast<jint>(est.observation_count),
        static_cast<jint>(est.active_mode),
        static_cast<jint>(est.huber_mean_cc),
        static_cast<jint>(est.margin),
        static_cast<jint>(est.matched_string_mask),
        static_cast<jint>(est.distinguishing_string_mask),
    };
    jintArray out = env->NewIntArray(11);
    if (out) env->SetIntArrayRegion(out, 0, 11, vals);
    return out;
}

JNIEXPORT jboolean JNICALL
Java_com_lixiaolai_tonus_core_TonusNative_capoReset(JNIEnv *, jclass) {
    return gSession.resetCapoDetector() ? JNI_TRUE : JNI_FALSE;
}

} // extern "C"
