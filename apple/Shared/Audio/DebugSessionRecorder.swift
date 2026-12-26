import Foundation
import Synchronization
import TonusCore

#if os(macOS)
import AppKit
#endif

/// Stream geometry & live peak metadata captured alongside each processed audio block.
public struct TonusAudioStreamInfo: Sendable, Equatable {
    public var sampleRate: UInt32
    public var tapSampleRate: Double
    public var channels: UInt32
    public var lastBufferFrames: UInt32
    public var lastPeakDb: Float
    public var droppedInputFrames: UInt64

    public static let empty = TonusAudioStreamInfo(
        sampleRate: 0,
        tapSampleRate: 0,
        channels: 0,
        lastBufferFrames: 0,
        lastPeakDb: -80,
        droppedInputFrames: 0
    )

    public init(
        sampleRate: UInt32,
        tapSampleRate: Double,
        channels: UInt32,
        lastBufferFrames: UInt32,
        lastPeakDb: Float,
        droppedInputFrames: UInt64
    ) {
        self.sampleRate = sampleRate
        self.tapSampleRate = tapSampleRate
        self.channels = channels
        self.lastBufferFrames = lastBufferFrames
        self.lastPeakDb = lastPeakDb
        self.droppedInputFrames = droppedInputFrames
    }
}

/// Active recording session status published to the compact Debug HUD.
public struct DebugSessionStatus: Sendable, Equatable {
    public var isRecording: Bool
    public var sessionURL: URL?
    public var recordedFrames: UInt64
    public var recordedAudioSamples: UInt64
    public var droppedAudioSamples: UInt64
    public var droppedTelemetryRecords: UInt64
    public var sampleRate: UInt32
    public var startedAt: Date?
    public var lastError: String?

    public static let idle = DebugSessionStatus(
        isRecording: false,
        sessionURL: nil,
        recordedFrames: 0,
        recordedAudioSamples: 0,
        droppedAudioSamples: 0,
        droppedTelemetryRecords: 0,
        sampleRate: 0,
        startedAt: nil,
        lastError: nil
    )
}

/// Context snapshot resolved on the writer queue (never on the CoreAudio RT thread)
/// so `telemetry.jsonl` records exact note spellings and string IDs.
public struct DebugSessionContext: Sendable, Equatable {
    public var a4Hz: Double
    public var sampleRate: UInt32
    public var tapSampleRate: Double
    public var channels: UInt32
    public var accidentalPref: TonusAccidentalKind
    public var tuningIsFlat: Bool
    public var manualStringIndex: Int32
    public var stringIds: [String]

    public init(
        a4Hz: Double = 440,
        sampleRate: UInt32 = 48_000,
        tapSampleRate: Double = 48_000,
        channels: UInt32 = 1,
        accidentalPref: TonusAccidentalKind = .auto,
        tuningIsFlat: Bool = false,
        manualStringIndex: Int32 = -1,
        stringIds: [String] = []
    ) {
        self.a4Hz = a4Hz
        self.sampleRate = sampleRate
        self.tapSampleRate = tapSampleRate
        self.channels = channels
        self.accidentalPref = accidentalPref
        self.tuningIsFlat = tuningIsFlat
        self.manualStringIndex = manualStringIndex
        self.stringIds = stringIds
    }
}

/// Fixed-layout C-compatible telemetry record copied on the CoreAudio RT thread
/// (zero String/Array/ARC allocations).
public struct DebugTelemetryRecord: Sendable {
    public var tsMs: Int64
    public var frameIdx: UInt64
    public var sampleRate: UInt32
    public var tapSampleRate: Double
    public var channels: UInt32
    public var bufferFrames: UInt32
    public var rmsDb: Float
    public var peakDb: Float
    public var rawHz: Float
    public var smoothedHz: Float
    public var confidence: Float
    public var rawConfidence: Float
    public var detectedMidi: Int32
    public var matchedStringIndex: Int32
    public var targetHz: Float
    public var cents: Float
    public var signalState: UInt8
    public var inTune: Bool
    public var decayFrozen: Bool
    public var micBlankActive: Bool
    public var gateState: UInt8
    public var rejectReason: UInt8
    public var hopRan: Bool
    public var envSlowRms: Float
    public var noiseFloorRms: Float
    public var inharmonicityB: Float
    public var a4RefHz: Double
    public var manualStringIndex: Int32

    public static let zero = DebugTelemetryRecord(
        tsMs: 0, frameIdx: 0, sampleRate: 0, tapSampleRate: 0, channels: 0, bufferFrames: 0,
        rmsDb: -80, peakDb: -80, rawHz: 0, smoothedHz: 0, confidence: 0, rawConfidence: 0,
        detectedMidi: 0, matchedStringIndex: -1, targetHz: 0, cents: 0,
        signalState: 0, inTune: false, decayFrozen: false, micBlankActive: false,
        gateState: 0, rejectReason: 0, hopRan: false,
        envSlowRms: 0, noiseFloorRms: 0, inharmonicityB: 0, a4RefHz: 440, manualStringIndex: -1
    )
}

/// Heap-allocated RT-safe ring buffers owned by `DebugSessionRecorder` for its entire lifetime.
/// Passed as a raw pointer into CoreAudio callbacks (zero `self` capture, zero ARC on RT thread).
public struct DebugCaptureRTState {
    public let bufLock: UnsafeMutablePointer<os_unfair_lock_s>
    public let active: UnsafeMutablePointer<Atomic<Bool>>
    public let audioBuf: UnsafeMutablePointer<Float>
    public let audioCap: Int
    public var audioWrite: Int
    public var audioRead: Int
    public let telemetryBuf: UnsafeMutablePointer<DebugTelemetryRecord>
    public let telemetryCap: Int
    public var telemetryWrite: Int
    public var telemetryRead: Int
    public let droppedAudio: UnsafeMutablePointer<Atomic<UInt64>>
    public let droppedTelemetry: UnsafeMutablePointer<Atomic<UInt64>>

    static func allocate(audioCap: Int = 262_144, telemetryCap: Int = 1024) -> UnsafeMutablePointer<DebugCaptureRTState> {
        let lock = UnsafeMutablePointer<os_unfair_lock_s>.allocate(capacity: 1)
        lock.initialize(to: os_unfair_lock_s())
        let active = UnsafeMutablePointer<Atomic<Bool>>.allocate(capacity: 1)
        active.initialize(to: Atomic<Bool>(false))
        let audio = UnsafeMutablePointer<Float>.allocate(capacity: audioCap)
        audio.initialize(repeating: 0, count: audioCap)
        let tel = UnsafeMutablePointer<DebugTelemetryRecord>.allocate(capacity: telemetryCap)
        tel.initialize(repeating: .zero, count: telemetryCap)
        let da = UnsafeMutablePointer<Atomic<UInt64>>.allocate(capacity: 1)
        da.initialize(to: Atomic<UInt64>(0))
        let dt = UnsafeMutablePointer<Atomic<UInt64>>.allocate(capacity: 1)
        dt.initialize(to: Atomic<UInt64>(0))

        let ptr = UnsafeMutablePointer<DebugCaptureRTState>.allocate(capacity: 1)
        ptr.initialize(to: DebugCaptureRTState(
            bufLock: lock,
            active: active,
            audioBuf: audio,
            audioCap: audioCap,
            audioWrite: 0,
            audioRead: 0,
            telemetryBuf: tel,
            telemetryCap: telemetryCap,
            telemetryWrite: 0,
            telemetryRead: 0,
            droppedAudio: da,
            droppedTelemetry: dt
        ))
        return ptr
    }

    static func deallocate(_ ptr: UnsafeMutablePointer<DebugCaptureRTState>) {
        let s = ptr.pointee
        s.bufLock.deallocate()
        s.active.deinitialize(count: 1)
        s.active.deallocate()
        s.audioBuf.deallocate()
        s.telemetryBuf.deinitialize(count: s.telemetryCap)
        s.telemetryBuf.deallocate()
        s.droppedAudio.deinitialize(count: 1)
        s.droppedAudio.deallocate()
        s.droppedTelemetry.deinitialize(count: 1)
        s.droppedTelemetry.deallocate()
        ptr.deinitialize(count: 1)
        ptr.deallocate()
    }

    /// Real-time safe push called from CoreAudio callback (never blocks, never allocates).
    public static func pushBlockRT(
        _ ptr: UnsafeMutablePointer<DebugCaptureRTState>,
        samples: UnsafePointer<Float>,
        sampleCount: Int,
        record: DebugTelemetryRecord
    ) {
        guard ptr.pointee.active.pointee.load(ordering: .relaxed) else { return }
        guard os_unfair_lock_trylock(ptr.pointee.bufLock) else {
            ptr.pointee.droppedAudio.pointee.wrappingAdd(UInt64(sampleCount), ordering: .relaxed)
            ptr.pointee.droppedTelemetry.pointee.wrappingAdd(1, ordering: .relaxed)
            return
        }
        defer { os_unfair_lock_unlock(ptr.pointee.bufLock) }
        guard ptr.pointee.active.pointee.load(ordering: .relaxed) else { return }

        // Push audio samples into ring buffer
        let aCap = ptr.pointee.audioCap
        var aw = ptr.pointee.audioWrite
        let ar = ptr.pointee.audioRead
        let aUsed = (aw - ar + aCap) % aCap
        let aFree = (aCap - 1) - aUsed
        let aWriteCount = min(sampleCount, aFree)
        if aWriteCount < sampleCount {
            ptr.pointee.droppedAudio.pointee.wrappingAdd(UInt64(sampleCount - aWriteCount), ordering: .relaxed)
        }
        let aBuf = ptr.pointee.audioBuf
        for i in 0..<aWriteCount {
            aBuf[aw] = samples[i]
            aw += 1
            if aw >= aCap { aw = 0 }
        }
        ptr.pointee.audioWrite = aw

        // Push fixed-layout telemetry record
        let tCap = ptr.pointee.telemetryCap
        let tw = ptr.pointee.telemetryWrite
        let tr = ptr.pointee.telemetryRead
        let tUsed = (tw - tr + tCap) % tCap
        if tUsed < (tCap - 1) {
            ptr.pointee.telemetryBuf[tw] = record
            let nextTw = tw + 1
            ptr.pointee.telemetryWrite = nextTw >= tCap ? 0 : nextTw
        } else {
            ptr.pointee.droppedTelemetry.pointee.wrappingAdd(1, ordering: .relaxed)
        }
    }
}

/// Pure helper constructing standard 44-byte RIFF/WAVE headers for IEEE 32-bit float mono PCM.
public enum DebugWavWriter {
    public static let headerSize = 44
    public static let ieeeFloatFormatTag: UInt16 = 3
    public static let bitsPerSample: UInt16 = 32

    public static func makeHeader(
        sampleRate: UInt32,
        channels: UInt16 = 1,
        dataByteCount: UInt32
    ) -> Data {
        let blockAlign = channels &* (bitsPerSample / 8)
        let byteRate = sampleRate &* UInt32(blockAlign)
        let riffSize = UInt32(36) &+ dataByteCount

        var data = Data(capacity: headerSize)
        data.append(contentsOf: Array("RIFF".utf8))
        appendLE(&data, riffSize)
        data.append(contentsOf: Array("WAVE".utf8))
        data.append(contentsOf: Array("fmt ".utf8))
        appendLE(&data, UInt32(16))
        appendLE(&data, ieeeFloatFormatTag)
        appendLE(&data, channels)
        appendLE(&data, sampleRate)
        appendLE(&data, byteRate)
        appendLE(&data, blockAlign)
        appendLE(&data, bitsPerSample)
        data.append(contentsOf: Array("data".utf8))
        appendLE(&data, dataByteCount)
        return data
    }

    private static func appendLE<T: FixedWidthInteger>(_ data: inout Data, _ value: T) {
        var le = value.littleEndian
        withUnsafeBytes(of: &le) { data.append(contentsOf: $0) }
    }
}

/// Pure JSONL formatter using the exact shared `TunerGaugeMath` helpers so logged
/// `needle_norm` and `needle_angle_deg` match the rendered gauge bit-for-bit.
public enum DebugTelemetryEncoder {
    public static func rmsToDb(_ rms: Float) -> Float {
        guard rms > 1e-5, rms.isFinite else { return -80.0 }
        return max(-80.0, min(0.0, 20.0 * log10(rms)))
    }

    public static func encodeLine(
        record r: DebugTelemetryRecord,
        context: DebugSessionContext,
        droppedAudioSamples: UInt64,
        droppedTelemetryFrames: UInt64
    ) -> Data? {
        let hasPitch = r.signalState == TonusSignalKind.pitch.rawValue && r.smoothedHz > 0
        let needleNorm = TunerGaugeMath.needleNorm(cents: Double(r.cents), hasSignal: hasPitch)
        let needleAngleDeg = TunerGaugeMath.needleAngleDegrees(cents: Double(r.cents), hasSignal: hasPitch)
        let noteName: String = hasPitch && r.detectedMidi > 0
            ? TonusTheoryAPI.spellNote(
                midi: r.detectedMidi,
                keySignatureFifths: 0,
                accidentalPref: context.accidentalPref,
                tuningIsFlat: context.tuningIsFlat
            )
            : ""
        let matchedString: Any = (r.matchedStringIndex >= 0 && Int(r.matchedStringIndex) < context.stringIds.count)
            ? context.stringIds[Int(r.matchedStringIndex)]
            : NSNull()

        let obj: [String: Any] = [
            "ts_ms": r.tsMs,
            "frame_idx": r.frameIdx,
            "sample_rate": r.sampleRate,
            "tap_sample_rate": r.tapSampleRate.isFinite ? r.tapSampleRate : 0,
            "channels": r.channels,
            "buffer_frames": r.bufferFrames,
            "rms_db": r.rmsDb.isFinite ? Double(r.rmsDb) : -80.0,
            "peak_db": r.peakDb.isFinite ? Double(r.peakDb) : -80.0,
            "raw_hz": (r.rawHz > 0 && r.rawHz.isFinite) ? Double(r.rawHz) : NSNull(),
            "smoothed_hz": (r.smoothedHz > 0 && r.smoothedHz.isFinite) ? Double(r.smoothedHz) : NSNull(),
            "confidence": r.confidence.isFinite ? Double(r.confidence) : 0.0,
            "raw_confidence": r.rawConfidence.isFinite ? Double(r.rawConfidence) : 0.0,
            "detected_midi": hasPitch ? r.detectedMidi : NSNull(),
            "note_name": noteName,
            "matched_string": matchedString,
            "target_hz": (hasPitch && r.targetHz > 0 && r.targetHz.isFinite) ? Double(r.targetHz) : NSNull(),
            "cents": (hasPitch && r.cents.isFinite) ? Double(r.cents) : NSNull(),
            "needle_norm": needleNorm,
            "needle_angle_deg": needleAngleDeg,
            "is_in_tune": r.inTune,
            "signal_state": Int(r.signalState),
            "gate_state": TonusDebugSnapshot.gateStateName(r.gateState),
            "reject_reason": TonusDebugSnapshot.rejectReasonName(r.rejectReason),
            "hop_ran": r.hopRan,
            "decay_frozen": r.decayFrozen,
            "mic_blank_active": r.micBlankActive,
            "noise_floor_db": Double(rmsToDb(r.noiseFloorRms)),
            "env_rms_db": Double(rmsToDb(r.envSlowRms)),
            "inharmonicity_b": r.inharmonicityB.isFinite ? Double(r.inharmonicityB) : 0.0,
            "a4_ref_hz": r.a4RefHz,
            "manual_string_index": r.manualStringIndex,
            "dropped_audio_samples": droppedAudioSamples,
            "dropped_telemetry_frames": droppedTelemetryFrames,
        ]
        guard var json = try? JSONSerialization.data(withJSONObject: obj, options: [.sortedKeys]) else {
            return nil
        }
        json.append(0x0A) // '\n'
        return json
    }
}

/// Manages lock-free capture + background file writing of `audio.wav` (IEEE Float32 mono)
/// and `telemetry.jsonl` under `Documents/TonusDebug/<YYYYMMDD-HHMMSS>/`.
public final class DebugSessionRecorder: @unchecked Sendable {
    public let rtStatePtr: UnsafeMutablePointer<DebugCaptureRTState>

    private let writerQueue = DispatchQueue(label: "com.lixiaolai.tonus.debug-writer", qos: .utility)
    private let statusLockPtr: UnsafeMutablePointer<os_unfair_lock_s>
    private var statusStorage: DebugSessionStatus = .idle
    private var contextStorage: DebugSessionContext = DebugSessionContext()

    // Owned exclusively by `writerQueue`
    private var wavHandle: FileHandle?
    private var jsonlHandle: FileHandle?
    private var drainTimer: DispatchSourceTimer?
    private var wavDataBytes: UInt64 = 0
    private var activeSampleRate: UInt32 = 48_000
    private var lastHeaderFlushBytes: UInt64 = 0
    private var audioScratch = [Float](repeating: 0, count: 16_384)
    private var telemetryScratch = [DebugTelemetryRecord](repeating: .zero, count: 256)

    public init() {
        self.rtStatePtr = DebugCaptureRTState.allocate()
        let sl = UnsafeMutablePointer<os_unfair_lock_s>.allocate(capacity: 1)
        sl.initialize(to: os_unfair_lock_s())
        self.statusLockPtr = sl
    }

    deinit {
        stop()
        DebugCaptureRTState.deallocate(rtStatePtr)
        statusLockPtr.deallocate()
    }

    public static func defaultBaseDirectory() -> URL {
        let docs = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first
            ?? FileManager.default.temporaryDirectory
        return docs.appendingPathComponent("TonusDebug", isDirectory: true)
    }

    public static func makeSessionFolderName(date: Date = Date()) -> String {
        let fmt = DateFormatter()
        fmt.locale = Locale(identifier: "en_US_POSIX")
        fmt.dateFormat = "yyyyMMdd-HHmmss"
        return fmt.string(from: date)
    }

    public var isRecording: Bool {
        rtStatePtr.pointee.active.pointee.load(ordering: .relaxed)
    }

    public func readStatus() -> DebugSessionStatus {
        os_unfair_lock_lock(statusLockPtr)
        defer { os_unfair_lock_unlock(statusLockPtr) }
        var st = statusStorage
        st.droppedAudioSamples = rtStatePtr.pointee.droppedAudio.pointee.load(ordering: .relaxed)
        st.droppedTelemetryRecords = rtStatePtr.pointee.droppedTelemetry.pointee.load(ordering: .relaxed)
        return st
    }

    public func updateContext(_ context: DebugSessionContext) {
        os_unfair_lock_lock(statusLockPtr)
        contextStorage = context
        os_unfair_lock_unlock(statusLockPtr)
    }

    private func readContext() -> DebugSessionContext {
        os_unfair_lock_lock(statusLockPtr)
        defer { os_unfair_lock_unlock(statusLockPtr) }
        return contextStorage
    }

    private func mutateStatus(_ body: (inout DebugSessionStatus) -> Void) {
        os_unfair_lock_lock(statusLockPtr)
        body(&statusStorage)
        os_unfair_lock_unlock(statusLockPtr)
    }

    @discardableResult
    public func start(
        baseDirectory: URL? = nil,
        context: DebugSessionContext = DebugSessionContext()
    ) throws -> URL {
        stop()
        let base = baseDirectory ?? Self.defaultBaseDirectory()
        let folderName = Self.makeSessionFolderName()
        var sessionURL = base.appendingPathComponent(folderName, isDirectory: true)
        if FileManager.default.fileExists(atPath: sessionURL.path) {
            let ms = Int((Date().timeIntervalSince1970.truncatingRemainder(dividingBy: 1.0)) * 1000)
            sessionURL = base.appendingPathComponent("\(folderName)-\(String(format: "%03d", ms))", isDirectory: true)
        }
        try FileManager.default.createDirectory(at: sessionURL, withIntermediateDirectories: true)

        let wavURL = sessionURL.appendingPathComponent("audio.wav")
        let jsonlURL = sessionURL.appendingPathComponent("telemetry.jsonl")
        let sr = context.sampleRate > 0 ? context.sampleRate : 48_000
        let header = DebugWavWriter.makeHeader(sampleRate: sr, channels: 1, dataByteCount: 0)

        guard FileManager.default.createFile(atPath: wavURL.path, contents: header),
              FileManager.default.createFile(atPath: jsonlURL.path, contents: Data()) else {
            throw NSError(domain: "com.lixiaolai.tonus.debug", code: 1, userInfo: [
                NSLocalizedDescriptionKey: "Failed to create debug session files at \(sessionURL.path)",
            ])
        }

        let wh = try FileHandle(forWritingTo: wavURL)
        try wh.seekToEnd()
        let jh = try FileHandle(forWritingTo: jsonlURL)

        updateContext(context)
        writerQueue.sync {
            self.wavHandle = wh
            self.jsonlHandle = jh
            self.wavDataBytes = 0
            self.lastHeaderFlushBytes = 0
            self.activeSampleRate = sr

            os_unfair_lock_lock(self.rtStatePtr.pointee.bufLock)
            self.rtStatePtr.pointee.audioWrite = 0
            self.rtStatePtr.pointee.audioRead = 0
            self.rtStatePtr.pointee.telemetryWrite = 0
            self.rtStatePtr.pointee.telemetryRead = 0
            self.rtStatePtr.pointee.droppedAudio.pointee.store(0, ordering: .relaxed)
            self.rtStatePtr.pointee.droppedTelemetry.pointee.store(0, ordering: .relaxed)
            self.rtStatePtr.pointee.active.pointee.store(true, ordering: .releasing)
            os_unfair_lock_unlock(self.rtStatePtr.pointee.bufLock)

            self.mutateStatus { st in
                st = DebugSessionStatus(
                    isRecording: true,
                    sessionURL: sessionURL,
                    recordedFrames: 0,
                    recordedAudioSamples: 0,
                    droppedAudioSamples: 0,
                    droppedTelemetryRecords: 0,
                    sampleRate: sr,
                    startedAt: Date(),
                    lastError: nil
                )
            }

            let timer = DispatchSource.makeTimerSource(queue: self.writerQueue)
            timer.schedule(deadline: .now() + .milliseconds(40), repeating: .milliseconds(40))
            timer.setEventHandler { [weak self] in
                self?.drainOnce(flushHeader: false)
            }
            timer.resume()
            self.drainTimer = timer
        }
        return sessionURL
    }

    public func stop() {
        rtStatePtr.pointee.active.pointee.store(false, ordering: .releasing)
        writerQueue.sync {
            self.drainTimer?.cancel()
            self.drainTimer = nil
            self.drainOnce(flushHeader: true)
            if let wh = self.wavHandle {
                self.patchWavHeader(wh)
                try? wh.close()
                self.wavHandle = nil
            }
            if let jh = self.jsonlHandle {
                try? jh.synchronize()
                try? jh.close()
                self.jsonlHandle = nil
            }
            self.mutateStatus { st in
                st.isRecording = false
            }
        }
    }

    /// Forces all currently queued RT samples and telemetry records to disk (useful in unit tests).
    public func flushNow() {
        writerQueue.sync {
            self.drainOnce(flushHeader: true)
        }
    }

    /// Update active WAV sample rate if audio engine starts with a different rate before samples arrive.
    public func syncSampleRateIfEmpty(_ sampleRate: UInt32) {
        guard sampleRate > 0 else { return }
        writerQueue.async {
            guard self.wavHandle != nil, self.wavDataBytes == 0, self.activeSampleRate != sampleRate else { return }
            self.activeSampleRate = sampleRate
            if let wh = self.wavHandle {
                self.patchWavHeader(wh)
            }
            self.mutateStatus { st in
                st.sampleRate = sampleRate
            }
        }
    }

    private func drainOnce(flushHeader: Bool) {
        guard let wh = wavHandle, let jh = jsonlHandle else { return }

        // 1. Drain audio samples
        var totalSamplesDrained: UInt64 = 0
        while true {
            var count = 0
            os_unfair_lock_lock(rtStatePtr.pointee.bufLock)
            let cap = rtStatePtr.pointee.audioCap
            let w = rtStatePtr.pointee.audioWrite
            var r = rtStatePtr.pointee.audioRead
            let avail = (w - r + cap) % cap
            count = min(avail, audioScratch.count)
            let buf = rtStatePtr.pointee.audioBuf
            for i in 0..<count {
                audioScratch[i] = buf[r]
                r += 1
                if r >= cap { r = 0 }
            }
            rtStatePtr.pointee.audioRead = r
            os_unfair_lock_unlock(rtStatePtr.pointee.bufLock)

            if count == 0 { break }
            let byteCount = count * MemoryLayout<Float>.size
            let chunkData = audioScratch.withUnsafeBufferPointer { bp -> Data in
                Data(bytes: bp.baseAddress!, count: byteCount)
            }
            do {
                try wh.write(contentsOf: chunkData)
                wavDataBytes += UInt64(byteCount)
                totalSamplesDrained += UInt64(count)
            } catch {
                mutateStatus { $0.lastError = "wav write: \(error.localizedDescription)" }
                break
            }
            if count < audioScratch.count { break }
        }

        // Periodically patch WAV header so even abrupt termination keeps readable audio
        if flushHeader || (wavDataBytes - lastHeaderFlushBytes) >= UInt64(activeSampleRate) * 4 {
            patchWavHeader(wh)
            lastHeaderFlushBytes = wavDataBytes
        }

        // 2. Drain telemetry records
        let ctx = readContext()
        let droppedAudio = rtStatePtr.pointee.droppedAudio.pointee.load(ordering: .relaxed)
        let droppedTel = rtStatePtr.pointee.droppedTelemetry.pointee.load(ordering: .relaxed)
        var totalFramesDrained: UInt64 = 0
        while true {
            var count = 0
            os_unfair_lock_lock(rtStatePtr.pointee.bufLock)
            let cap = rtStatePtr.pointee.telemetryCap
            let w = rtStatePtr.pointee.telemetryWrite
            var r = rtStatePtr.pointee.telemetryRead
            let avail = (w - r + cap) % cap
            count = min(avail, telemetryScratch.count)
            let buf = rtStatePtr.pointee.telemetryBuf
            for i in 0..<count {
                telemetryScratch[i] = buf[r]
                r += 1
                if r >= cap { r = 0 }
            }
            rtStatePtr.pointee.telemetryRead = r
            os_unfair_lock_unlock(rtStatePtr.pointee.bufLock)

            if count == 0 { break }
            var batch = Data()
            batch.reserveCapacity(count * 384)
            for i in 0..<count {
                if let line = DebugTelemetryEncoder.encodeLine(
                    record: telemetryScratch[i],
                    context: ctx,
                    droppedAudioSamples: droppedAudio,
                    droppedTelemetryFrames: droppedTel
                ) {
                    batch.append(line)
                }
            }
            if !batch.isEmpty {
                do {
                    try jh.write(contentsOf: batch)
                    totalFramesDrained += UInt64(count)
                } catch {
                    mutateStatus { $0.lastError = "jsonl write: \(error.localizedDescription)" }
                    break
                }
            }
            if count < telemetryScratch.count { break }
        }

        if totalSamplesDrained > 0 || totalFramesDrained > 0 {
            mutateStatus { st in
                st.recordedAudioSamples += totalSamplesDrained
                st.recordedFrames += totalFramesDrained
            }
        }
    }

    private func patchWavHeader(_ wh: FileHandle) {
        let capped = UInt32(min(wavDataBytes, UInt64(UInt32.max - 36)))
        let header = DebugWavWriter.makeHeader(sampleRate: activeSampleRate, channels: 1, dataByteCount: capped)
        do {
            try wh.seek(toOffset: 0)
            try wh.write(contentsOf: header)
            try wh.seekToEnd()
        } catch {
            mutateStatus { $0.lastError = "wav header: \(error.localizedDescription)" }
        }
    }

    #if os(macOS)
    public static func copyPathToPasteboard(_ url: URL) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(url.path, forType: .string)
    }

    public static func revealInFinder(_ url: URL) {
        NSWorkspace.shared.activateFileViewerSelecting([url])
    }
    #endif
}
