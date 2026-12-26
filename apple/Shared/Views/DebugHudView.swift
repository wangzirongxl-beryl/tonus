import SwiftUI
import TonusCore

/// Compact, off-by-default diagnostics HUD displaying real-time DSP telemetry,
/// exact computed needle geometry, and one-click WAV + JSONL session controls.
public struct DebugHudView: View {
    let store: TonusStore

    public init(store: TonusStore) {
        self.store = store
    }

    private var hasPitch: Bool {
        store.frame.signalState == .pitch && store.frame.frequencyHz > 0
    }

    private var needleNorm: Double {
        TunerGaugeMath.needleNorm(cents: Double(store.frame.cents), hasSignal: hasPitch)
    }

    private var needleDeg: Double {
        TunerGaugeMath.needleAngleDegrees(cents: Double(store.frame.cents), hasSignal: hasPitch)
    }

    private var noteText: String {
        guard hasPitch, store.frame.detectedMidi > 0 else { return "—" }
        return store.spelledNoteName(for: store.frame.detectedMidi)
    }

    private var matchedStringText: String {
        guard let preset = store.currentPreset,
              store.frame.matchedStringIndex >= 0,
              Int(store.frame.matchedStringIndex) < preset.strings.count else {
            return "—"
        }
        return preset.strings[Int(store.frame.matchedStringIndex)].id
    }

    private var srText: String {
        let s = store.audioStreamInfo
        guard s.sampleRate > 0 else { return "—" }
        let tap = s.tapSampleRate > 0 ? "\(Int(s.tapSampleRate.rounded()))" : "—"
        return "\(s.sampleRate) (tap \(tap), \(s.channels)ch)"
    }

    private var nfDbText: String {
        let nf = store.debugInfo.noiseFloorRms
        guard nf > 0 else { return "—" }
        return String(format: "%.1f", DebugTelemetryEncoder.rmsToDb(nf))
    }

    private var rawHzText: String {
        store.debugInfo.rawHz > 0 ? String(format: "%.2f", store.debugInfo.rawHz) : "—"
    }

    private var smoothedHzText: String {
        hasPitch ? String(format: "%.2f", store.frame.frequencyHz) : "—"
    }

    private var targetHzText: String {
        hasPitch && store.frame.targetFrequencyHz > 0 ? String(format: "%.2f", store.frame.targetFrequencyHz) : "—"
    }

    private var centsText: String {
        hasPitch ? String(format: "%+.2f", store.frame.cents) : "—"
    }

    private var stateText: String {
        let gate = store.debugInfo.gateStateLabel
        let reject = store.debugInfo.rejectReasonLabel
        return reject == "none" ? gate : "\(gate)/\(reject)"
    }

    private var bankText: String {
        let st = store.sampleBankStatus
        if !store.audioEngine.isRunning && !st.steel && !st.nylon {
            return "—"
        }
        if st.steel && st.nylon {
            return "S✓ N✓"
        }
        if !st.steel && !st.nylon {
            return "fallback"
        }
        return "S\(st.steel ? "✓" : "—") N\(st.nylon ? "✓" : "—")"
    }

    private var sessionStatus: DebugSessionStatus {
        store.debugSessionStatus
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: TonusMetrics.spaceSM) {
            controlsRow
            metricsGrid
        }
        .padding(.horizontal, TonusMetrics.spaceXL)
        .padding(.vertical, TonusMetrics.spaceSM)
        .background(store.palette.wellTop)
    }

    private var controlsRow: some View {
        HStack(spacing: TonusMetrics.spaceSM) {
            Label("DEBUG", systemImage: "ladybug.fill")
                .font(.system(size: TonusMetrics.debugHudFontSize, weight: .bold, design: .monospaced))
                .foregroundStyle(sessionStatus.isRecording ? store.palette.flatIndicator : store.palette.accentBright)

            Button {
                store.toggleDebugRecording()
            } label: {
                Label(
                    sessionStatus.isRecording ? "Stop Session" : "Record Session",
                    systemImage: sessionStatus.isRecording ? "stop.circle.fill" : "record.circle"
                )
                .font(.caption.weight(.semibold))
                .foregroundStyle(sessionStatus.isRecording ? store.palette.onFlatIndicator : .primary)
            }
            .controlSize(.small)
            .buttonStyle(.bordered)
            .tint(sessionStatus.isRecording ? store.palette.flatIndicator : store.palette.accent)

            if let url = sessionStatus.sessionURL {
                Text(url.path)
                    .font(.system(size: TonusMetrics.debugHudFontSize, design: .monospaced))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .frame(maxWidth: TonusMetrics.debugHudPathMaxWidth, alignment: .leading)
                    .help(url.path)

                Text(verbatim: "\(sessionStatus.recordedFrames)f")
                    .font(.system(size: TonusMetrics.debugHudFontSize, design: .monospaced))
                    .foregroundStyle(.tertiary)
                    .monospacedDigit()

                #if os(macOS)
                Button {
                    DebugSessionRecorder.copyPathToPasteboard(url)
                } label: {
                    Image(systemName: "doc.on.doc")
                        .frame(minWidth: TonusMetrics.spaceLG)
                        .contentShape(Rectangle())
                }
                .controlSize(.small)
                .buttonStyle(.bordered)
                .help("Copy session path")
                .accessibilityLabel("Copy session path")

                Button {
                    DebugSessionRecorder.revealInFinder(url)
                } label: {
                    Image(systemName: "folder")
                        .frame(minWidth: TonusMetrics.spaceLG)
                        .contentShape(Rectangle())
                }
                .controlSize(.small)
                .buttonStyle(.bordered)
                .help("Reveal in Finder")
                .accessibilityLabel("Reveal in Finder")
                #endif
            }

            if !store.micActive {
                Text("Mic paused")
                    .font(.caption2.monospaced())
                    .foregroundStyle(store.palette.flatIndicator)
            }

            if let err = sessionStatus.lastError ?? store.audioErrorMessage {
                Text(err)
                    .font(.caption2.monospaced())
                    .foregroundStyle(TonusStudioColor.meterClipRose)
                    .lineLimit(1)
            }

            Spacer(minLength: 0)

            let drops = sessionStatus.droppedAudioSamples + sessionStatus.droppedTelemetryRecords + store.audioStreamInfo.droppedInputFrames
            if drops > 0 {
                Text(verbatim: "drops \(drops)")
                    .font(.caption2.monospaced())
                    .foregroundStyle(TonusStudioColor.meterClipRose)
                    .monospacedDigit()
            }

            Button {
                store.toggleDebugMode()
            } label: {
                Image(systemName: "xmark")
                    .font(.caption.weight(.semibold))
                    .frame(minWidth: TonusMetrics.controlHeightMac, minHeight: TonusMetrics.controlHeightMac)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.borderless)
            .help("Hide Debug Mode (⌘⇧D)")
            .accessibilityLabel("Close Debug Mode")
        }
    }

    private var metricsGrid: some View {
        ViewThatFits(in: .horizontal) {
            metricsGridLayout(columns: Array(repeating: GridItem(.flexible(minimum: TonusMetrics.debugHudCellMinWidth), spacing: TonusMetrics.spaceSM, alignment: .leading), count: 8))
            metricsGridLayout(columns: Array(repeating: GridItem(.flexible(minimum: TonusMetrics.debugHudCellMinWidth), spacing: TonusMetrics.spaceSM, alignment: .leading), count: 4))
            metricsGridLayout(columns: [GridItem(.adaptive(minimum: TonusMetrics.debugHudCellMinWidth), spacing: TonusMetrics.spaceSM, alignment: .leading)])
        }
    }

    private func metricsGridLayout(columns: [GridItem]) -> some View {
        LazyVGrid(
            columns: columns,
            alignment: .leading,
            spacing: TonusMetrics.spaceXS
        ) {
            metricCell("sr", srText)
            metricCell("buf", store.audioStreamInfo.lastBufferFrames > 0 ? "\(store.audioStreamInfo.lastBufferFrames)" : "—")
            metricCell("rms_db", String(format: "%.1f", store.frame.db))
            metricCell("peak_db", String(format: "%.1f", store.audioStreamInfo.lastPeakDb))
            metricCell("nf_db", nfDbText)
            metricCell("raw_hz", rawHzText)
            metricCell("smooth_hz", smoothedHzText)
            metricCell("note", noteText)
            metricCell("string", matchedStringText)
            metricCell("target_hz", targetHzText)
            metricCell("cents", centsText)
            metricCell("needle_norm", String(format: "%+.3f", needleNorm))
            metricCell("needle_deg", String(format: "%+.2f°", needleDeg))
            metricCell("conf", String(format: "%.3f", hasPitch ? store.frame.confidence : store.debugInfo.rawConfidence))
            metricCell("bank", bankText)
            metricCell("state", stateText)
        }
    }

    private func metricCell(_ label: String, _ value: String) -> some View {
        VStack(alignment: .leading, spacing: TonusMetrics.spaceZero) {
            Text(verbatim: label)
                .font(.system(size: TonusMetrics.debugHudFontSize - 1, weight: .medium, design: .monospaced))
                .foregroundStyle(.tertiary)
                .lineLimit(1)
            Text(verbatim: value)
                .font(.system(size: TonusMetrics.debugHudFontSize, weight: .semibold, design: .monospaced))
                .foregroundStyle(.primary)
                .monospacedDigit()
                .lineLimit(1)
                .minimumScaleFactor(0.75)
        }
    }
}
