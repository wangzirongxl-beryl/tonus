#ifndef TONUS_AUDIO_STATE_H
#define TONUS_AUDIO_STATE_H

#include <atomic>
#include <chrono>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <functional>
#include <thread>

namespace tonus {

constexpr size_t kRingCapacity = 16384;
constexpr size_t kMaxScratchFrames = 4096;

enum class CaptureState : uint8_t {
    Stopped = 0,
    Active = 1,
    ResetPending = 2,
};

struct OutputCaptureScope {
    bool captureActive{false};
    uint64_t gen{0};
    size_t readCursor{0};
    size_t avail{0};
};

struct InputCaptureScope {
    bool active{false};
    uint64_t gen{0};
};

/// Single-owner handshake managing capture ring/scratch lifetime across input,
/// output (real-time), and control threads.
///
/// Ownership invariants:
/// - `ring_` and `scratch_` are never zeroed while an input or output callback can
///   still access them.
/// - `requestStopCapture` signals `ResetPending` and waits for render-thread cursor
///   reset & acknowledgment (`resetAckSeq_ >= reqSeq`, `Stopped`, zero in-flight
///   callbacks touching `ring_`/`scratch_`) before zeroing buffers for reuse.
/// - If an output callback paused right after reading `captureActive == true` and
///   resumes after `ResetPending` is set, it finishes rendering without overlapping
///   writes, suppresses stale pitch publication, skips `ringRead_` rollback, and
///   performs the O(1) cursor reset & acknowledgment.
class CaptureRingState {
public:
    CaptureRingState() = default;

    CaptureRingState(const CaptureRingState &) = delete;
    CaptureRingState &operator=(const CaptureRingState &) = delete;

    // Control thread only (after input stream is closed or before opening).
    bool prepareStartCapture() noexcept {
        if (captureState_.load(std::memory_order_acquire) != CaptureState::Stopped) {
            return false;
        }
        if (!waitForZeroRingUsers(5)) {
            return false;
        }
        captureDisconnected_.store(false, std::memory_order_release);
        zeroBuffersAndResetState();
        captureGen_.fetch_add(1, std::memory_order_acq_rel);
        captureState_.store(CaptureState::Active, std::memory_order_release);
        return true;
    }

    // Control thread only: call strictly AFTER input stream stop+close has returned.
    // Returns true once render-thread reset has been acknowledged and buffers are zeroed.
    bool requestStopCapture(
        bool outputRunning,
        const std::function<bool()> &isOutputAlive = nullptr,
        uint32_t timeoutMs = 250
    ) noexcept {
        const CaptureState cur = captureState_.load(std::memory_order_acquire);
        if (cur == CaptureState::Stopped) {
            if (waitForZeroRingUsers(5)) {
                captureDisconnected_.store(false, std::memory_order_release);
                zeroBuffersAndResetState();
                return true;
            }
            return false;
        }

        const uint64_t reqSeq = resetRequestSeq_.fetch_add(1, std::memory_order_acq_rel) + 1;
        captureState_.store(CaptureState::ResetPending, std::memory_order_release);

        auto waitUntilIdle = [&](uint32_t limitMs) -> bool {
            const auto deadline = std::chrono::steady_clock::now() + std::chrono::milliseconds(limitMs);
            while (std::chrono::steady_clock::now() < deadline) {
                const bool acked = resetAckSeq_.load(std::memory_order_acquire) >= reqSeq &&
                                   captureState_.load(std::memory_order_acquire) == CaptureState::Stopped;
                const bool noRingUsers = inputCallbackInFlight_.load(std::memory_order_acquire) == 0 &&
                                         outputRingInFlight_.load(std::memory_order_acquire) == 0;
                if (acked && noRingUsers) {
                    return true;
                }
                const bool alive = outputRunning && (!isOutputAlive || isOutputAlive());
                if (!alive && noRingUsers) {
                    // Output stream is not running and no callback holds ring/scratch.
                    resetCursorsAndResampler();
                    captureState_.store(CaptureState::Stopped, std::memory_order_release);
                    resetAckSeq_.store(resetRequestSeq_.load(std::memory_order_acquire), std::memory_order_release);
                    return true;
                }
                std::this_thread::sleep_for(std::chrono::microseconds(100));
            }
            return false;
        };

        if (!waitUntilIdle(timeoutMs)) {
            return false;
        }
        captureDisconnected_.store(false, std::memory_order_release);
        zeroBuffersAndResetState();
        return true;
    }

    // Wait-free RT error callback hook (no mutex, no stream close).
    void markInputDisconnected() noexcept {
        captureDisconnected_.store(true, std::memory_order_release);
        CaptureState expected = CaptureState::Active;
        if (captureState_.compare_exchange_strong(
                expected,
                CaptureState::ResetPending,
                std::memory_order_acq_rel,
                std::memory_order_acquire
            )) {
            resetRequestSeq_.fetch_add(1, std::memory_order_acq_rel);
        }
    }

    bool isCaptureRunning() const noexcept {
        return captureState_.load(std::memory_order_acquire) == CaptureState::Active &&
               !captureDisconnected_.load(std::memory_order_acquire);
    }

    bool wasDisconnected() const noexcept {
        return captureDisconnected_.load(std::memory_order_acquire);
    }

    CaptureState state() const noexcept {
        return captureState_.load(std::memory_order_acquire);
    }

    uint64_t droppedFrames() const noexcept {
        return droppedFrames_.load(std::memory_order_relaxed);
    }

    size_t ringReadCursor() const noexcept {
        return ringRead_.load(std::memory_order_acquire);
    }

    size_t ringWriteCursor() const noexcept {
        return ringWrite_.load(std::memory_order_acquire);
    }

    // RT input thread: enter guard before pushing samples.
    InputCaptureScope beginInputCallback() noexcept {
        inputCallbackInFlight_.fetch_add(1, std::memory_order_acq_rel);
        if (captureState_.load(std::memory_order_acquire) != CaptureState::Active) {
            inputCallbackInFlight_.fetch_sub(1, std::memory_order_acq_rel);
            return InputCaptureScope{false, 0};
        }
        const uint64_t gen = captureGen_.load(std::memory_order_acquire);
        return InputCaptureScope{true, gen};
    }

    void pushInputFrames(
        const InputCaptureScope &scope,
        const float *samples,
        int32_t numFrames,
        int32_t channels,
        double inputRate,
        double coreRate
    ) noexcept {
        if (!scope.active || !samples || numFrames <= 0 || channels <= 0) return;
        const double step = inputRate / coreRate;
        const bool needsResample = std::fabs(step - 1.0) > 1e-4;
        for (int32_t i = 0; i < numFrames; ++i) {
            const float mono = samples[i * channels];
            if (!needsResample) {
                pushSample(mono);
                continue;
            }
            if (!hasLastSample_) {
                lastSample_ = mono;
                hasLastSample_ = true;
                resamplePos_ = 0.0;
                continue;
            }
            while (resamplePos_ < 1.0) {
                const float frac = static_cast<float>(resamplePos_);
                const float interp = lastSample_ + (mono - lastSample_) * frac;
                pushSample(interp);
                resamplePos_ += step;
            }
            resamplePos_ -= 1.0;
            lastSample_ = mono;
        }
    }

    void endInputCallback(const InputCaptureScope &scope) noexcept {
        if (scope.active) {
            inputCallbackInFlight_.fetch_sub(1, std::memory_order_acq_rel);
        }
    }

    // RT output thread: enter scope before reading ring_ / scratch_.
    OutputCaptureScope beginOutputCallback() noexcept {
        OutputCaptureScope scope{};
        outputRingInFlight_.fetch_add(1, std::memory_order_acq_rel);
        const CaptureState st = captureState_.load(std::memory_order_acquire);
        if (st != CaptureState::Active) {
            // Release ring guard immediately when capture is not Active.
            outputRingInFlight_.fetch_sub(1, std::memory_order_acq_rel);
            return scope;
        }
        scope.captureActive = true;
        scope.gen = captureGen_.load(std::memory_order_acquire);
        scope.readCursor = ringRead_.load(std::memory_order_relaxed);
        const size_t w = ringWrite_.load(std::memory_order_acquire);
        scope.avail = (w + kRingCapacity - scope.readCursor) % kRingCapacity;
        return scope;
    }

    // RT output thread: copy `chunk` frames into internal scratch_ buffer.
    float *popScratchChunk(OutputCaptureScope &scope, size_t chunk) noexcept {
        if (!scope.captureActive || scope.avail < chunk || chunk > kMaxScratchFrames) {
            return nullptr;
        }
        size_t r = scope.readCursor;
        for (size_t i = 0; i < chunk; ++i) {
            scratch_[i] = ring_[r];
            r = (r + 1) % kRingCapacity;
        }
        scope.readCursor = r;
        scope.avail -= chunk;
        return scratch_;
    }

    // RT output thread: finalize cursor update / stale-pitch suppression / reset ack.
    // Returns true iff pitch fields from this block remain valid to publish.
    bool finishOutputCallback(const OutputCaptureScope &scope, bool *outDidReset = nullptr) noexcept {
        if (outDidReset) *outDidReset = false;
        const bool sameActiveGen = scope.captureActive &&
                                   captureState_.load(std::memory_order_acquire) == CaptureState::Active &&
                                   captureGen_.load(std::memory_order_acquire) == scope.gen;
        if (sameActiveGen) {
            ringRead_.store(scope.readCursor, std::memory_order_release);
            outputRingInFlight_.fetch_sub(1, std::memory_order_acq_rel);
            return true;
        }

        // Release ring guard before acknowledging Stopped so control thread sees zero ring users.
        if (scope.captureActive) {
            outputRingInFlight_.fetch_sub(1, std::memory_order_acq_rel);
        }

        // Complete render-owned O(1) cursor reset only once input callback is quiescent.
        if (captureState_.load(std::memory_order_acquire) == CaptureState::ResetPending &&
            inputCallbackInFlight_.load(std::memory_order_acquire) == 0 &&
            outputRingInFlight_.load(std::memory_order_acquire) == 0) {
            const uint64_t req = resetRequestSeq_.load(std::memory_order_acquire);
            resetCursorsAndResampler();
            CaptureState expected = CaptureState::ResetPending;
            if (captureState_.compare_exchange_strong(
                    expected,
                    CaptureState::Stopped,
                    std::memory_order_acq_rel,
                    std::memory_order_acquire
                )) {
                resetAckSeq_.store(req, std::memory_order_release);
                if (outDidReset) *outDidReset = true;
            }
        }
        return false;
    }

    // Control-thread safe direct read for diagnostics/tests when quiescent.
    float ringAt(size_t idx) const noexcept { return ring_[idx % kRingCapacity]; }
    float scratchAt(size_t idx) const noexcept { return scratch_[idx % kMaxScratchFrames]; }

private:
    void pushSample(float sample) noexcept {
        const size_t w = ringWrite_.load(std::memory_order_relaxed);
        const size_t r = ringRead_.load(std::memory_order_acquire);
        const size_t next = (w + 1) % kRingCapacity;
        if (next == r) {
            droppedFrames_.fetch_add(1, std::memory_order_relaxed);
            return;
        }
        ring_[w] = sample;
        ringWrite_.store(next, std::memory_order_release);
    }

    bool waitForZeroRingUsers(uint32_t limitMs) const noexcept {
        const auto deadline = std::chrono::steady_clock::now() + std::chrono::milliseconds(limitMs);
        do {
            if (inputCallbackInFlight_.load(std::memory_order_acquire) == 0 &&
                outputRingInFlight_.load(std::memory_order_acquire) == 0) {
                return true;
            }
            std::this_thread::sleep_for(std::chrono::microseconds(50));
        } while (std::chrono::steady_clock::now() < deadline);
        return false;
    }

    void resetCursorsAndResampler() noexcept {
        ringWrite_.store(0, std::memory_order_relaxed);
        ringRead_.store(0, std::memory_order_relaxed);
        droppedFrames_.store(0, std::memory_order_relaxed);
        resamplePos_ = 0.0;
        lastSample_ = 0.0f;
        hasLastSample_ = false;
    }

    void zeroBuffersAndResetState() noexcept {
        resetCursorsAndResampler();
        std::memset(ring_, 0, sizeof(ring_));
        std::memset(scratch_, 0, sizeof(scratch_));
    }

    std::atomic<CaptureState> captureState_{CaptureState::Stopped};
    std::atomic<bool> captureDisconnected_{false};
    std::atomic<uint64_t> captureGen_{0};
    std::atomic<uint64_t> resetRequestSeq_{0};
    std::atomic<uint64_t> resetAckSeq_{0};
    std::atomic<uint32_t> inputCallbackInFlight_{0};
    std::atomic<uint32_t> outputRingInFlight_{0};

    double resamplePos_{0.0};
    float lastSample_{0.0f};
    bool hasLastSample_{false};

    float ring_[kRingCapacity]{};
    float scratch_[kMaxScratchFrames]{};
    std::atomic<size_t> ringWrite_{0};
    std::atomic<size_t> ringRead_{0};
    std::atomic<uint64_t> droppedFrames_{0};
};

} // namespace tonus

#endif // TONUS_AUDIO_STATE_H
