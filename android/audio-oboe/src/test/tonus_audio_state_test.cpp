#include <cassert>
#include <chrono>
#include <condition_variable>
#include <cstdio>
#include <mutex>
#include <thread>
#include <vector>

#include "../main/cpp/tonus_audio_state.h"

int main() {
    using namespace tonus;

    // 1. Deterministic interleaving: pause output callback IMMEDIATELY after reading captureActive == true,
    //    request stop from control thread, verify buffers are NOT zeroed while paused, resume output,
    //    and verify: no overlapping buffer access, no stale pitch publish, no lost output, no cursor rollback.
    CaptureRingState st;
    assert(st.prepareStartCapture());

    // Push 512 deterministic input samples (non-zero sentinel).
    std::vector<float> input(512);
    for (size_t i = 0; i < 512; ++i) {
        input[i] = 0.25f + static_cast<float>(i) * 0.001f;
    }
    {
        auto inScope = st.beginInputCallback();
        assert(inScope.active);
        st.pushInputFrames(inScope, input.data(), 512, 1, 48000.0, 48000.0);
        st.endInputCallback(inScope);
    }
    assert(st.ringWriteCursor() == 512);
    assert(st.ringReadCursor() == 0);

    std::mutex mu;
    std::condition_variable cv;
    bool pausedAfterReadTrue = false;
    bool resumeOutput = false;
    bool stopReturned = false;
    bool stopOk = false;
    bool publishPitchResult = true;
    bool didResetResult = false;
    bool chunkAllMatched = true;
    float renderedSample = 0.0f;

    std::thread outputThread([&]() {
        auto outScope = st.beginOutputCallback();
        assert(outScope.captureActive);
        assert(outScope.avail == 512);

        // Pause IMMEDIATELY after reading captureActive == true.
        {
            std::unique_lock<std::mutex> lk(mu);
            pausedAfterReadTrue = true;
            cv.notify_all();
            cv.wait(lk, [&]() { return resumeOutput; });
        }

        // After control thread requested stop, buffer MUST still retain untouched input samples.
        float *scratch = st.popScratchChunk(outScope, 512);
        assert(scratch != nullptr);
        for (size_t i = 0; i < 512; ++i) {
            if (scratch[i] != input[i]) {
                chunkAllMatched = false;
                break;
            }
        }
        renderedSample = scratch[0] * 0.5f; // Output block preserved (non-zero).
        publishPitchResult = st.finishOutputCallback(outScope, &didResetResult);
    });

    {
        std::unique_lock<std::mutex> lk(mu);
        cv.wait(lk, [&]() { return pausedAfterReadTrue; });
    }

    std::thread controlThread([&]() {
        stopOk = st.requestStopCapture(true, []() { return true; }, 500);
        std::lock_guard<std::mutex> lk(mu);
        stopReturned = true;
        cv.notify_all();
    });

    // Give control thread time to enter ResetPending wait; verify it does NOT prematurely return or zero ring_.
    std::this_thread::sleep_for(std::chrono::milliseconds(15));
    {
        std::lock_guard<std::mutex> lk(mu);
        assert(!stopReturned);
        assert(st.state() == CaptureState::ResetPending);
        assert(st.ringAt(0) == input[0]); // Still intact while output callback is paused!
        resumeOutput = true;
        cv.notify_all();
    }

    outputThread.join();
    controlThread.join();

    assert(stopOk);
    assert(chunkAllMatched);
    assert(renderedSample > 0.1f);
    assert(!publishPitchResult); // No stale pitch published!
    assert(didResetResult);
    assert(st.state() == CaptureState::Stopped);
    assert(st.ringReadCursor() == 0);  // No cursor rollback to 512!
    assert(st.ringWriteCursor() == 0);
    assert(st.ringAt(0) == 0.0f);      // Zeroed safely AFTER render ack!
    assert(st.scratchAt(0) == 0.0f);

    // 2. Verify clean reuse after stop acknowledgment.
    assert(st.prepareStartCapture());
    assert(st.isCaptureRunning());
    {
        auto inScope = st.beginInputCallback();
        st.pushInputFrames(inScope, input.data(), 256, 1, 48000.0, 48000.0);
        st.endInputCallback(inScope);
    }
    auto out2 = st.beginOutputCallback();
    assert(out2.captureActive && out2.avail == 256);
    float *sc2 = st.popScratchChunk(out2, 256);
    assert(sc2 != nullptr && sc2[0] == input[0]);
    bool pub2 = st.finishOutputCallback(out2, nullptr);
    assert(pub2);
    assert(st.ringReadCursor() == 256);

    // 3. Verify input disconnection transitions to ResetPending, suppresses pitch, and resets on render thread.
    st.markInputDisconnected();
    assert(!st.isCaptureRunning());
    assert(st.wasDisconnected());
    auto out3 = st.beginOutputCallback();
    assert(!out3.captureActive);
    bool didReset3 = false;
    bool pub3 = st.finishOutputCallback(out3, &didReset3);
    assert(!pub3);
    assert(didReset3);
    assert(st.state() == CaptureState::Stopped);
    assert(st.requestStopCapture(true));
    assert(!st.wasDisconnected());

    std::puts("tonus_audio_state_test OK");
    return 0;
}
