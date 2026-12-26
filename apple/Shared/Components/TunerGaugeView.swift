import SwiftUI
import TonusCore

/// Pure shared gauge needle geometry helper so rendered needle rotation and
/// Debug Mode telemetry (`needle_norm`, `needle_angle_deg`) are bit-identical.
public enum TunerGaugeMath {
    public static func needleNorm(
        cents: Double,
        hasSignal: Bool = true,
        centsRange: Double = TonusMetrics.gaugeCentsRange,
        innerCentsRange: Double = TonusMetrics.gaugeInnerCentsRange,
        innerArcFraction: Double = TonusMetrics.gaugeInnerArcFraction
    ) -> Double {
        guard hasSignal, cents.isFinite, centsRange > 0 else { return 0 }
        let sign = cents < 0 ? -1.0 : 1.0
        let absC = abs(cents)
        guard innerCentsRange > 0, centsRange > innerCentsRange, innerArcFraction > 0, innerArcFraction < 1 else {
            return max(-1.0, min(1.0, cents / centsRange))
        }
        if absC <= innerCentsRange {
            return sign * (absC / innerCentsRange) * innerArcFraction
        }
        let t = min(1.0, (absC - innerCentsRange) / (centsRange - innerCentsRange))
        let smoothOuter = t * (2.0 - t)
        return sign * (innerArcFraction + (1.0 - innerArcFraction) * smoothOuter)
    }

    public static func needleAngleDegrees(
        cents: Double,
        hasSignal: Bool = true,
        centsRange: Double = TonusMetrics.gaugeCentsRange,
        arcEndDeg: Double = TonusMetrics.gaugeArcEndDeg
    ) -> Double {
        needleNorm(cents: cents, hasSignal: hasSignal, centsRange: centsRange) * arcEndDeg
    }
}

/// Unified display-layer state mirroring the single authoritative DSP in-tune decision
/// (150 ms continuous enter within tolerance, +2¢ exit hysteresis, zero extra ±10¢ UI hold).
public struct TunerDirectionPillState: Sendable, Equatable {
    public private(set) var isLockHeld: Bool = false
    public private(set) var heldStringIndex: Int32 = -1

    public init() {}

    public mutating func update(
        hasSignal: Bool,
        inTune: Bool,
        cents: Double,
        toleranceCents: Double,
        matchedStringIndex: Int32,
        hysteresisCents: Double = TonusMetrics.gaugeDirectionHysteresisCents
    ) -> Bool {
        _ = toleranceCents
        _ = hysteresisCents
        guard hasSignal, cents.isFinite, inTune else {
            isLockHeld = false
            heldStringIndex = -1
            return false
        }
        isLockHeld = true
        heldStringIndex = matchedStringIndex
        return true
    }
}

/// Center dial hero content rendered inside the acoustic bezel of `TunerGaugeView`.
/// Never emits `"—"` as a giant bold black bar on silence, string identification, or chime blanking.
public enum TunerGaugeHeroContent: Sendable, Equatable {
    case note(text: String, inTune: Bool, showCheckmarkBadge: Bool)
    case identifying
    case allTuned
    case idlePlaceholder
}

public enum TunerGaugeHeroState {
    @MainActor
    public static func resolve(store: TonusStore) -> TunerGaugeHeroContent {
        let isBlanked = store.frame.micBlankActive
        let isIdentifying = !isBlanked && store.frame.signalState == .identifying
        let isWrongString = !isBlanked && store.frame.signalState == .wrongString
        let hasSignal = !isBlanked && store.frame.signalState == .pitch && store.frame.frequencyHz > 0
        let targetString = store.resolvedTargetString()

        if isBlanked {
            if let midi = store.lastLockedMidi {
                return .note(
                    text: store.spelledNoteName(for: midi),
                    inTune: true,
                    showCheckmarkBadge: true
                )
            }
            if !store.autoMode, let str = targetString {
                return .note(
                    text: store.spelledNoteName(for: store.effectiveMidi(for: str)),
                    inTune: true,
                    showCheckmarkBadge: true
                )
            }
            return .allTuned
        }
        if isIdentifying {
            return .identifying
        }
        if isWrongString {
            if let str = targetString {
                return .note(
                    text: store.spelledNoteName(for: store.effectiveMidi(for: str)),
                    inTune: false,
                    showCheckmarkBadge: false
                )
            }
            return .idlePlaceholder
        }
        if hasSignal {
            let noteText: String
            if store.frame.matchedStringIndex >= 0
                && (store.autoMode || store.frame.matchedStringIndex == Int32(store.selectedStringIndex)),
               let str = targetString {
                noteText = store.spelledNoteName(for: store.effectiveMidi(for: str))
            } else if !store.autoMode, let str = targetString {
                noteText = store.spelledNoteName(for: store.effectiveMidi(for: str))
            } else {
                noteText = store.spelledNoteName(for: store.frame.detectedMidi)
            }
            return .note(
                text: noteText,
                inTune: store.frame.inTune,
                showCheckmarkBadge: false
            )
        }
        // In manual lock mode, show the user's locked target string; in auto mode on silence,
        // NEVER show a fake default E2 note or an ugly "—" bar!
        if !store.autoMode, let str = targetString {
            return .note(
                text: store.spelledNoteName(for: store.effectiveMidi(for: str)),
                inTune: false,
                showCheckmarkBadge: false
            )
        }
        return store.isAllTuned ? .allTuned : .idlePlaceholder
    }
}

private struct DirectionSlotKey: Equatable {
    let isBlanked: Bool
    let isIdentifying: Bool
    let isWrongString: Bool
    let hasSignal: Bool
    let calmInTune: Bool
    let effectiveDirection: TonusDirectionKind
    let micActive: Bool
    let signalState: TonusSignalKind
}

/// Precision arc needle gauge + live sound-wave rings + in-tune lock-ring burst +
/// scrolling pitch trail & reactive harmonic spectrum well + 12-segment LED dB meter,
/// ported verbatim from `archive/spike-pwa` (`TunerGauge.tsx`).
public struct TunerGaugeView: View {
    let store: TonusStore
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @ScaledMetric(relativeTo: .subheadline) private var headerHeight: CGFloat = TonusMetrics.gaugeIconButtonSize
    @ScaledMetric(relativeTo: .headline) private var directionPillHeight: CGFloat = TonusMetrics.gaugeDirectionPillMinHeight
    @ScaledMetric(relativeTo: .caption) private var statusCaptionHeight: CGFloat = TonusMetrics.gaugeStatusCaptionHeight
    @ScaledMetric(relativeTo: .callout) private var readoutSideWidth: CGFloat = TonusMetrics.gaugeReadoutSideWidth
    @ScaledMetric(relativeTo: .callout) private var readoutRowHeight: CGFloat = TonusMetrics.gaugeReadoutRowHeight
    @ScaledMetric(relativeTo: .caption2) private var meterLabelHeight: CGFloat = TonusMetrics.gaugeMeterLabelHeight
    @ScaledMetric(relativeTo: .caption) private var footerHeight: CGFloat = TonusMetrics.gaugeFooterHeight

    public init(store: TonusStore) {
        self.store = store
    }

    private var isBlanked: Bool {
        store.frame.micBlankActive
    }
    private var isIdentifying: Bool {
        !isBlanked && store.frame.signalState == .identifying
    }
    private var isWrongString: Bool {
        !isBlanked && store.frame.signalState == .wrongString
    }
    private var isActive: Bool { store.micActive || store.isSelfTesting || hasSignal || isIdentifying || isWrongString }
    private var hasSignal: Bool {
        !isBlanked && store.frame.signalState == .pitch && store.frame.frequencyHz > 0
    }
    private var hasLiveAudio: Bool {
        isActive && store.frame.db > TonusMetrics.gaugeLiveAudioFloorDb
    }
    private var needleAngleDeg: Double {
        TunerGaugeMath.needleAngleDegrees(cents: Double(store.frame.cents), hasSignal: hasSignal)
    }
    private var calmInTune: Bool {
        hasSignal && store.frame.inTune && store.isDirectionPillSuppressed
    }
    private var effectiveDirection: TonusDirectionKind {
        guard hasSignal else { return .none }
        return calmInTune ? .perfect : store.frame.direction
    }
    private var indicatorColor: Color {
        guard hasSignal else { return .secondary }
        return store.palette.pitchColor(
            cents: Double(store.frame.cents),
            toleranceCents: store.toleranceCents,
            inTune: store.frame.inTune
        )
    }

    private var targetString: TuningStringDef? {
        store.resolvedTargetString()
    }

    private var heroDisplay: TunerGaugeHeroContent {
        TunerGaugeHeroState.resolve(store: store)
    }

    private var showInTuneDialAccent: Bool {
        (hasSignal && store.frame.inTune) || isBlanked
    }

    private var targetFreqHz: Double? {
        if isBlanked {
            if let midi = store.lastLockedMidi {
                return store.targetFrequencyHz(midi: midi)
            }
            if !store.autoMode, let str = targetString {
                return store.targetFrequencyHz(midi: store.effectiveMidi(for: str))
            }
            return nil
        }
        if isIdentifying { return nil }
        if hasSignal && store.frame.targetFrequencyHz > 0 && (store.autoMode || store.frame.matchedStringIndex == Int32(store.selectedStringIndex)) {
            return Double(store.frame.targetFrequencyHz)
        }
        if isWrongString, let str = targetString {
            return store.targetFrequencyHz(midi: store.effectiveMidi(for: str))
        }
        if !store.autoMode, let str = targetString {
            return store.targetFrequencyHz(midi: store.effectiveMidi(for: str))
        }
        return nil
    }

    private var centsDisplay: String {
        guard hasSignal else { return "—" }
        let rounded = Int(Double(store.frame.cents).rounded())
        return rounded > 0 ? "+\(rounded)" : "\(rounded)"
    }

    private var activeHeaderBadgeText: String? {
        if isBlanked {
            return store.t("tuner", "chimePauseBadge", fallback: "Chime pause")
        }
        if store.isSelfTesting {
            return store.t("tuner", "testing", fallback: "Self-testing...")
        }
        return nil
    }

    private var directionSlotState: DirectionSlotKey {
        DirectionSlotKey(
            isBlanked: isBlanked,
            isIdentifying: isIdentifying,
            isWrongString: isWrongString,
            hasSignal: hasSignal,
            calmInTune: calmInTune,
            effectiveDirection: effectiveDirection,
            micActive: store.micActive,
            signalState: store.frame.signalState
        )
    }

    private var headerBadgeColor: Color {
        if isBlanked {
            return store.palette.flatIndicator
        }
        return store.palette.accentBright
    }

    private var friendlyInputLabel: String {
        if store.isSelfTesting {
            return store.t("tuner", "selfTest", fallback: "Test")
        }
        let raw = store.availableInputs.first(where: { $0.id == store.selectedInputId })?.name ?? ""
        return store.localizedInputDeviceName(raw)
    }

    private var levelPct: Double {
        guard isActive else { return 0 }
        return max(
            0,
            min(
                100,
                ((Double(store.frame.db) - TonusMetrics.gaugeMeterFloorDb) / TonusMetrics.gaugeMeterSpanDb) * 100.0
            )
        )
    }

    public var body: some View {
        TonusCard(palette: store.palette) {
            ZStack {
                // Subtle reactive radial mood glow when guitar sound is heard
                RadialGradient(
                    colors: [
                        showInTuneDialAccent ? store.palette.inTuneSoft : TonusStudioColor.gaugeWarnGlow,
                        .clear,
                    ],
                    center: UnitPoint(x: 0.5, y: 0.40),
                    startRadius: 8,
                    endRadius: 340
                )
                .opacity((hasSignal || isBlanked) ? 1.0 : (hasLiveAudio ? 0.5 : 0.0))
                .animation(.easeOut(duration: 0.30), value: hasSignal)
                .animation(.easeOut(duration: 0.30), value: showInTuneDialAccent)
                .allowsHitTesting(false)

                VStack(spacing: TonusMetrics.spaceSM) {
                    headerRow
                    arcGaugeSection
                        .padding(.top, TonusMetrics.gaugeHeaderToArcGap)
                    Spacer(minLength: TonusMetrics.spaceZero)
                    footerRow
                }
                .padding(.horizontal, TonusMetrics.spaceLG)
                .padding(.vertical, TonusMetrics.spaceMD)
            }
            .clipShape(RoundedRectangle(cornerRadius: TonusMetrics.radiusLG, style: .continuous))
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    private var headerRow: some View {
        HStack(spacing: TonusMetrics.spaceSM) {
            if let badgeText = activeHeaderBadgeText {
                HStack(spacing: TonusMetrics.spaceXS) {
                    Circle()
                        .fill(headerBadgeColor)
                        .frame(width: TonusMetrics.gaugeStatusDotSize, height: TonusMetrics.gaugeStatusDotSize)
                    Text(badgeText)
                        .font(.subheadline.weight(.medium))
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
            } else if store.micActive {
                Button {
                    store.toggleMic()
                } label: {
                    HStack(spacing: TonusMetrics.spaceXS) {
                        Circle()
                            .fill(store.palette.accentBright)
                            .frame(width: TonusMetrics.gaugeStatusDotSize, height: TonusMetrics.gaugeStatusDotSize)
                        Text(store.t("tuner", "micLiveBadge", fallback: "Mic Live"))
                            .font(.subheadline.weight(.medium))
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .help(store.t("tuner", "listenHelpStop", fallback: "Stop microphone listening (⌘L)"))
                .accessibilityLabel(store.t("tuner", "listenHelpStop", fallback: "Stop microphone listening (⌘L)"))
                .accessibilityIdentifier("tuner-live-stop-badge")
            }
            Spacer()
            HStack(spacing: TonusMetrics.spaceXS) {
                GaugeBorderlessIconButton(
                    systemImage: "waveform.path.ecg",
                    label: store.t("tuner", "selfTest", fallback: "Test"),
                    active: store.isSelfTesting,
                    tint: store.isSelfTesting ? store.palette.accentBright : .secondary,
                    activeBackground: store.palette.accentSoft
                ) {
                    store.runSelfTest()
                }
                GaugeBorderlessIconButton(
                    systemImage: "speaker.wave.2",
                    label: store.t("tuner", "playRef", fallback: "Tone"),
                    active: false,
                    tint: store.palette.accentBright,
                    activeBackground: store.palette.accentSoft
                ) {
                    store.playReferenceTone()
                }
                .disabled(targetString == nil)
            }
        }
        .frame(minHeight: headerHeight)
    }

    private var arcGaugeSection: some View {
        VStack(spacing: TonusMetrics.spaceXS) {
            ArcNeedleGaugeCanvas(
                palette: store.palette,
                hasSignal: hasSignal,
                inTune: showInTuneDialAccent,
                cents: Double(store.frame.cents),
                needleAngleDeg: needleAngleDeg,
                toleranceCents: store.toleranceCents
            )
            .accessibilityLabel(store.t("tuner", "pitchGauge", fallback: "Pitch gauge"))
            .accessibilityValue(hasSignal ? String(format: "%.1f cents", store.frame.cents) : store.t("tuner", "noSignal", fallback: "No signal"))
            .overlay {
                // Hero note, pulse rings, and lock burst live strictly in `.overlay` so 96x96 rings
                // and glyph swaps exert 0.0 pt layout effect on the arc container.
                GeometryReader { geo in
                    ZStack {
                        if !reduceMotion && !isBlanked && (hasLiveAudio || hasSignal) {
                            TonusSoundPulseRing(
                                color: hasSignal ? indicatorColor : store.palette.flatIndicator,
                                lineWidth: TonusMetrics.hairline,
                                size: TonusMetrics.gaugePulseRingSize,
                                repeats: true
                            )
                        }
                        if !reduceMotion && store.lockBurstKey > 0 && hasSignal && store.frame.inTune {
                            LockBurstRing(color: store.palette.inTuneColor, size: TonusMetrics.gaugePulseRingSize)
                                .id(store.lockBurstKey)
                        }

                        HStack(spacing: TonusMetrics.spaceXS) {
                            Image(systemName: "chevron.left")
                                .font(.headline.weight(.bold))
                                .foregroundStyle(indicatorColor)
                                .opacity(hasSignal && effectiveDirection == .low ? 1 : 0)
                                .offset(x: hasSignal && effectiveDirection == .low ? 0 : TonusMetrics.spaceXS)
                            heroCenterContent
                            Image(systemName: "chevron.right")
                                .font(.headline.weight(.bold))
                                .foregroundStyle(indicatorColor)
                                .opacity(hasSignal && effectiveDirection == .high ? 1 : 0)
                                .offset(x: hasSignal && effectiveDirection == .high ? 0 : -TonusMetrics.spaceXS)
                        }
                        .scaleEffect(reduceMotion || !hasSignal ? 1.0 : (1.0 + min(0.08, Double(store.frame.rms) * 0.35)))
                        .animation(reduceMotion ? nil : .easeOut(duration: 0.15), value: store.frame.rms)
                    }
                    .frame(height: TonusMetrics.gaugeNoteHeroHeight)
                    .position(x: geo.size.width * 0.5, y: geo.size.height * 0.717)
                }
                .allowsHitTesting(false)
            }
            .aspectRatio(TonusMetrics.gaugeMaxAspectRatio, contentMode: .fit)
            .frame(maxWidth: TonusMetrics.gaugeMaxWidth)
            .frame(maxWidth: .infinity)

            // Arm's-length bold direction pill + permanently reserved caption row directly beneath the arc
            directionPill
                .padding(.top, TonusMetrics.spaceXS)

            // Cents & frequency readout cleanly below direction pill (equal fixed slots -> 0.0 pt separator shift, zero AX overflow)
            ViewThatFits(in: .horizontal) {
                HStack(spacing: TonusMetrics.spaceSM) {
                    Text(verbatim: "\(centsDisplay) ¢")
                        .monospacedDigit()
                        .foregroundStyle(hasSignal ? indicatorColor : .secondary)
                        .lineLimit(1)
                        .minimumScaleFactor(0.60)
                        .frame(width: readoutSideWidth, alignment: .trailing)
                    Text(verbatim: "·")
                        .foregroundStyle(.tertiary)
                    Text(verbatim: hasSignal
                        ? String(format: "%.1f Hz", store.frame.frequencyHz)
                        : targetFreqHz.map { String(format: "%.1f Hz", $0) } ?? store.t("tuner", "autoMode", fallback: "Auto"))
                        .monospacedDigit()
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .minimumScaleFactor(0.60)
                        .frame(width: readoutSideWidth, alignment: .leading)
                }
                HStack(spacing: TonusMetrics.spaceSM) {
                    Text(verbatim: "\(centsDisplay) ¢")
                        .monospacedDigit()
                        .foregroundStyle(hasSignal ? indicatorColor : .secondary)
                        .lineLimit(1)
                        .minimumScaleFactor(0.60)
                        .frame(maxWidth: readoutSideWidth, alignment: .trailing)
                    Text(verbatim: "·")
                        .foregroundStyle(.tertiary)
                    Text(verbatim: hasSignal
                        ? String(format: "%.1f Hz", store.frame.frequencyHz)
                        : targetFreqHz.map { String(format: "%.1f Hz", $0) } ?? store.t("tuner", "autoMode", fallback: "Auto"))
                        .monospacedDigit()
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .minimumScaleFactor(0.60)
                        .frame(maxWidth: readoutSideWidth, alignment: .leading)
                }
            }
            .font(.callout.weight(.semibold).monospaced())
            .monospacedDigit()
            .frame(maxWidth: .infinity)
            .frame(minHeight: readoutRowHeight)
        }
    }

    private var heroCenterContent: some View {
        Group {
            switch heroDisplay {
            case let .note(text, inTune, showCheckmarkBadge):
                Text(text)
                    .font(.system(size: TonusMetrics.gaugeNoteCompactSize, weight: .heavy, design: .rounded))
                    .foregroundStyle(inTune ? store.palette.inTuneColor : .primary)
                    .monospacedDigit()
                    .lineLimit(1)
                    .minimumScaleFactor(0.85)
                    .overlay(alignment: .topTrailing) {
                        if showCheckmarkBadge {
                            Image(systemName: "checkmark.circle.fill")
                                .font(.system(size: TonusMetrics.gaugeLockBadgeSize, weight: .bold))
                                .foregroundStyle(store.palette.inTuneColor)
                                .offset(x: TonusMetrics.gaugeLockBadgeOffsetX, y: TonusMetrics.gaugeLockBadgeOffsetY)
                        }
                    }
            case .identifying:
                Image(systemName: "waveform")
                    .font(.system(size: TonusMetrics.gaugePlaceholderIconSize, weight: .regular))
                    .foregroundStyle(.secondary)
                    .accessibilityLabel(store.t("tuner", "identifyingString", fallback: "Identifying string"))
            case .allTuned:
                Image(systemName: "checkmark")
                    .font(.system(size: TonusMetrics.gaugePlaceholderIconSize, weight: .light))
                    .foregroundStyle(store.palette.inTuneColor)
                    .accessibilityLabel(store.t("tuner", "allTuned", fallback: "All Tuned!"))
            case .idlePlaceholder:
                Image(systemName: "tuningfork")
                    .font(.system(size: TonusMetrics.gaugePlaceholderIconSize, weight: .regular))
                    .foregroundStyle(.secondary.opacity(TonusMetrics.gaugeIdleIconOpacity))
                    .accessibilityLabel(store.t("tuner", "noSignal", fallback: "No signal"))
            }
        }
        .frame(width: TonusMetrics.gaugeHeroContentWidth, height: TonusMetrics.gaugeNoteHeroHeight)
        .animation(nil, value: heroDisplay)
    }

    private var directionPill: some View {
        VStack(spacing: TonusMetrics.spaceXS) {
            directionRowA
                .frame(height: directionPillHeight)
            directionRowB
                .frame(height: statusCaptionHeight)
        }
        .animation(nil, value: directionSlotState)
    }

    @ViewBuilder
    private var directionRowA: some View {
        if isBlanked {
            lockedStatusPill
                .accessibilityIdentifier("tuner-blanking-pill")
        } else if isIdentifying {
            HStack(spacing: TonusMetrics.spaceXS) {
                ProgressView()
                    .controlSize(.small)
                Text(store.t("tuner", "identifyingString", fallback: "Identifying string"))
                    .lineLimit(1)
                    .minimumScaleFactor(0.72)
            }
            .font(.system(size: TonusMetrics.gaugeDirectionPillFontSize, weight: .semibold, design: .rounded))
            .foregroundStyle(.secondary)
            .padding(.horizontal, TonusMetrics.spaceLG)
            .frame(height: directionPillHeight)
            .background(Capsule().fill(Color.primary.opacity(TonusMetrics.opacitySubtle * 0.6)))
            .accessibilityIdentifier("tuner-identifying-pill")
        } else if isWrongString {
            let note = targetString.map { store.spelledNoteName(for: store.effectiveMidi(for: $0)) } ?? "—"
            let prompt = String(
                format: store.t("tuner", "wrongStringPrompt", fallback: "Re-pluck %@ string"),
                note
            )
            HStack(spacing: TonusMetrics.spaceXS) {
                Image(systemName: "arrow.counterclockwise")
                Text(verbatim: prompt)
                    .lineLimit(1)
                    .minimumScaleFactor(0.72)
            }
            .font(.system(size: TonusMetrics.gaugeDirectionPillFontSize, weight: .bold, design: .rounded))
            .foregroundStyle(store.palette.flatIndicator)
            .padding(.horizontal, TonusMetrics.spaceLG)
            .frame(height: directionPillHeight)
            .background(
                ZStack {
                    RoundedRectangle(cornerRadius: directionPillHeight * 0.5, style: .circular)
                        .fill(store.palette.flatIndicator.opacity(TonusMetrics.opacitySubtle))
                    RoundedRectangle(cornerRadius: directionPillHeight * 0.5, style: .circular)
                        .strokeBorder(store.palette.flatIndicator.opacity(TonusMetrics.opacityStrong), lineWidth: TonusMetrics.strokeThin)
                }
            )
            .accessibilityIdentifier("tuner-wrong-string-pill")
        } else if hasSignal {
            if calmInTune {
                lockedStatusPill
            } else if effectiveDirection == .none {
                Text(store.t("tuner", "confirmingInTune", fallback: "Confirming"))
                    .font(.system(size: TonusMetrics.gaugeDirectionPillFontSize, weight: .semibold, design: .rounded))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .minimumScaleFactor(0.72)
                    .padding(.horizontal, TonusMetrics.spaceLG)
                    .frame(height: directionPillHeight)
                    .background(Capsule().fill(Color.primary.opacity(TonusMetrics.opacitySubtle * 0.6)))
            } else {
                let text = effectiveDirection == .low
                    ? "← \(store.t("tuner", "tooLow", fallback: "Flat · Tighten"))"
                    : "\(store.t("tuner", "tooHigh", fallback: "Sharp · Loosen")) →"
                Text(verbatim: text)
                    .font(.system(size: TonusMetrics.gaugeDirectionPillFontSize, weight: .bold, design: .rounded))
                    .foregroundStyle(indicatorColor)
                    .lineLimit(1)
                    .minimumScaleFactor(0.72)
                    .padding(.horizontal, TonusMetrics.spaceLG)
                    .frame(height: directionPillHeight)
                    .background(
                        ZStack {
                            RoundedRectangle(cornerRadius: directionPillHeight * 0.5, style: .circular)
                                .fill(indicatorColor.opacity(TonusMetrics.opacitySubtle))
                            RoundedRectangle(cornerRadius: directionPillHeight * 0.5, style: .circular)
                                .strokeBorder(indicatorColor.opacity(TonusMetrics.opacityStrong), lineWidth: TonusMetrics.strokeThin)
                        }
                    )
            }
        } else {
            let tooltip = store.micActive
                ? store.t("tuner", "listenHelpStop", fallback: "Stop microphone listening (⌘L)")
                : store.t("tuner", "listenHelpStart", fallback: "Start microphone listening (⌘L)")
            Button {
                store.toggleMic()
            } label: {
                Image(systemName: store.micActive ? "mic.fill" : "mic")
                    .font(.system(size: TonusMetrics.gaugeMicIconSize, weight: .semibold))
                    .foregroundStyle(store.micActive ? store.palette.accentBright : store.palette.accentContrast)
                    .frame(width: directionPillHeight, height: directionPillHeight)
                    .background(
                        Circle()
                            .fill(store.micActive ? store.palette.accentSoft : store.palette.accent)
                    )
                    .overlay(
                        Circle()
                            .strokeBorder(
                                store.micActive ? store.palette.accentBright.opacity(TonusMetrics.opacityStrong) : .clear,
                                lineWidth: TonusMetrics.strokeThin
                            )
                    )
                    .contentShape(Circle())
            }
            .buttonStyle(GaugeIconPressStyle())
            .help(tooltip)
            .accessibilityLabel(tooltip)
            .accessibilityValue(
                store.micActive
                    ? store.t("tuner", "micLiveBadge", fallback: "Mic Live")
                    : store.t("tuner", "standby", fallback: "Standby")
            )
            .accessibilityIdentifier("tuner-mic-toggle")
        }
    }

    private var lockedStatusPill: some View {
        HStack(spacing: TonusMetrics.spaceXS) {
            Image(systemName: "checkmark.circle.fill")
            Text(store.t("tuner", "locked", fallback: "Locked"))
                .lineLimit(1)
                .minimumScaleFactor(0.72)
        }
        .font(.system(size: TonusMetrics.gaugeDirectionPillFontSize, weight: .bold, design: .rounded))
        .foregroundStyle(store.palette.inTuneColor)
        .padding(.horizontal, TonusMetrics.spaceLG)
        .frame(height: directionPillHeight)
        .background(
            ZStack {
                RoundedRectangle(cornerRadius: directionPillHeight * 0.5, style: .circular)
                    .fill(store.palette.inTuneSoft)
                RoundedRectangle(cornerRadius: directionPillHeight * 0.5, style: .circular)
                    .strokeBorder(store.palette.inTuneColor.opacity(TonusMetrics.opacityStrong), lineWidth: TonusMetrics.strokeThin)
            }
        )
    }

    @ViewBuilder
    private var directionRowB: some View {
        if isBlanked {
            Text(store.t("tuner", "micPausedBriefly", fallback: "Mic paused briefly"))
                .font(.caption.weight(.medium))
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .minimumScaleFactor(0.72)
        } else if !isIdentifying && !isWrongString && !hasSignal && store.micActive {
            let statusPrompt: String = switch store.frame.signalState {
            case .weak:
                store.t("tuner", "weakSignal", fallback: "Signal weak · Move closer or re-pluck")
            case .noise:
                store.t("tuner", "noiseDetected", fallback: "Pluck one open string")
            default:
                store.t("tuner", "pluckToStart", fallback: "Pluck a string")
            }
            Text(statusPrompt)
                .font(.caption.weight(.medium))
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .minimumScaleFactor(0.72)
        } else {
            Color.clear
        }
    }

    private var footerRow: some View {
        let micAndA4 = HStack(spacing: TonusMetrics.spaceXS) {
            if store.availableInputs.count > 1 {
                Menu {
                    ForEach(store.availableInputs) { dev in
                        Button(store.localizedInputDeviceName(dev.name)) {
                            store.selectInputDevice(dev.id)
                        }
                    }
                } label: {
                    Label(
                        store.localizedInputDeviceName(store.availableInputs.first(where: { $0.id == store.selectedInputId })?.name ?? ""),
                        systemImage: "waveform.badge.mic"
                    )
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.tail)
                }
                .menuStyle(.borderlessButton)
                .help(store.t("tuner", "inputDeviceHelp", fallback: "Choose microphone input device"))
            } else {
                Text(friendlyInputLabel)
                    .font(.caption.monospaced())
                    .foregroundStyle(.tertiary)
                    .lineLimit(1)
                    .truncationMode(.tail)
            }
            Text(verbatim: "·")
                .font(.caption.monospaced())
                .foregroundStyle(.tertiary)
            Text(verbatim: "A4 \(Int(store.a4Hz)) Hz")
                .font(.caption.monospaced())
                .foregroundStyle(.tertiary)
                .monospacedDigit()
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
                .layoutPriority(1)
        }

        let dbMeter = VStack(alignment: .trailing, spacing: TonusMetrics.spaceXS) {
            Text(isActive ? (store.frame.db <= -75 ? "—" : "\(Int(store.frame.db.rounded())) dB") : "—")
                .font(.caption2.monospaced())
                .foregroundStyle(.tertiary)
                .monospacedDigit()
                .lineLimit(1)
                .minimumScaleFactor(0.75)
                .frame(minHeight: meterLabelHeight)
            HStack(spacing: TonusMetrics.gaugeLedSpacing) {
                ForEach(0..<TonusMetrics.gaugeLedSegments, id: \.self) { idx in
                    let thresholdPct = Double(idx) * (100.0 / Double(TonusMetrics.gaugeLedSegments)) + TonusMetrics.gaugeLedLitMarginPct
                    let lit = isActive && levelPct > thresholdPct
                    let segColor: Color = !lit
                        ? store.palette.borderSubtle
                        : idx >= 10
                            ? TonusStudioColor.meterClipRose
                            : idx >= 8
                                ? store.palette.flatIndicator
                                : store.palette.accentBright
                    RoundedRectangle(cornerRadius: TonusMetrics.gaugeLedRadius, style: .continuous)
                        .fill(segColor)
                        .frame(maxWidth: .infinity, maxHeight: TonusMetrics.gaugeLedHeight)
                }
            }
        }
        .frame(width: TonusMetrics.gaugeLedMeterWidth)
        .accessibilityLabel("dB")

        return ViewThatFits(in: .horizontal) {
            HStack(spacing: TonusMetrics.spaceMD) {
                micAndA4
                Spacer(minLength: TonusMetrics.spaceXS)
                dbMeter
            }
            VStack(alignment: .leading, spacing: TonusMetrics.spaceXS) {
                micAndA4
                HStack(spacing: TonusMetrics.spaceZero) {
                    Spacer(minLength: TonusMetrics.spaceZero)
                    dbMeter
                }
            }
        }
        .frame(minHeight: footerHeight)
    }
}

private struct GaugeBorderlessIconButton: View {
    let systemImage: String
    let label: String
    let active: Bool
    let tint: Color
    let activeBackground: Color
    let action: () -> Void
    @State private var isHovered = false

    var body: some View {
        Button(action: action) {
            Image(systemName: systemImage)
                .font(.system(size: TonusMetrics.gaugeIconGlyphSize, weight: .semibold))
                .foregroundStyle(tint)
                .frame(width: TonusMetrics.gaugeIconButtonSize, height: TonusMetrics.gaugeIconButtonSize)
                .background(
                    RoundedRectangle(cornerRadius: TonusMetrics.radiusControl, style: .continuous)
                        .fill(active ? activeBackground : (isHovered ? Color.primary.opacity(TonusMetrics.opacitySubtle) : .clear))
                )
                .contentShape(Rectangle())
        }
        .buttonStyle(GaugeIconPressStyle())
        .onHover { isHovered = $0 }
        .accessibilityLabel(label)
        .help(label)
    }
}

private struct GaugeIconPressStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.90 : 1.0)
            .animation(.easeOut(duration: 0.12), value: configuration.isPressed)
    }
}

private struct LockBurstRing: View {
    let color: Color
    let size: CGFloat
    @State private var expanded = false

    var body: some View {
        Circle()
            .strokeBorder(color, lineWidth: TonusMetrics.strokeMed)
            .frame(width: size, height: size)
            .scaleEffect(expanded ? 1.42 : 0.84)
            .opacity(expanded ? 0.0 : 0.90)
            .onAppear {
                withAnimation(.timingCurve(0.16, 1.0, 0.3, 1.0, duration: 0.70)) {
                    expanded = true
                }
            }
            .allowsHitTesting(false)
    }
}

/// Engraved precision arc dial (360×212 coordinate space, MAX_ANGLE = 54°), tapered glowing needle,
/// acoustic center bezel, and major/mid/minor tick marks matching `TunerGauge.tsx`.
/// The rotating needle is drawn in a GPU-rotated overlay so frame 0 renders exact deflection
/// immediately and live pitch updates animate smoothly under Swift 6 strict concurrency.
private struct ArcNeedleGaugeCanvas: View {
    let palette: TonusPalette
    let hasSignal: Bool
    let inTune: Bool
    let cents: Double
    let needleAngleDeg: Double
    let toleranceCents: Double

    var body: some View {
        ZStack {
            Canvas { ctx, size in
            let s = min(size.width / 360.0, size.height / 212.0)
            let ox = (size.width - 360.0 * s) * 0.5
            let oy = (size.height - 212.0 * s) * 0.5

            func pt(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
                CGPoint(x: ox + x * s, y: oy + y * s)
            }
            func polar(_ cx: CGFloat, _ cy: CGFloat, _ r: CGFloat, _ angleDeg: Double) -> CGPoint {
                let rad = (angleDeg - 90.0) * .pi / 180.0
                return pt(cx + r * CGFloat(cos(rad)), cy + r * CGFloat(sin(rad)))
            }

            let arcCX: CGFloat = 180
            let arcCY: CGFloat = 196
            let arcR: CGFloat = 152
            let maxAng = TonusMetrics.gaugeArcEndDeg
            let tolAng = max(3.0, TunerGaugeMath.needleAngleDegrees(cents: toleranceCents, hasSignal: true))

            // Outer recessed track
            var outerTrack = Path()
            outerTrack.addArc(
                center: pt(arcCX, arcCY),
                radius: arcR * s,
                startAngle: .degrees(-90 - maxAng - 3),
                endAngle: .degrees(-90 + maxAng + 3),
                clockwise: false
            )
            ctx.stroke(outerTrack, with: .color(palette.borderSubtle), style: StrokeStyle(lineWidth: 12 * s, lineCap: .round))

            // Inner crisp rail
            var innerRail = Path()
            innerRail.addArc(
                center: pt(arcCX, arcCY),
                radius: arcR * s,
                startAngle: .degrees(-90 - maxAng),
                endAngle: .degrees(-90 + maxAng),
                clockwise: false
            )
            ctx.stroke(innerRail, with: .color(palette.borderStrong), style: StrokeStyle(lineWidth: 2 * s, lineCap: .round))

            // Subtle ±50¢ linear-zone inner arc divider so linear vs compressed range reads clearly
            let innerZoneAng = TunerGaugeMath.needleAngleDegrees(cents: TonusMetrics.gaugeInnerCentsRange, hasSignal: true)
            var linearBand = Path()
            linearBand.addArc(
                center: pt(arcCX, arcCY),
                radius: (arcR - 29) * s,
                startAngle: .degrees(-90 - innerZoneAng),
                endAngle: .degrees(-90 + innerZoneAng),
                clockwise: false
            )
            ctx.stroke(
                linearBand,
                with: .color(palette.borderStrong.opacity(0.65)),
                style: StrokeStyle(lineWidth: 1.2 * s, lineCap: .round, dash: [3 * s, 3 * s])
            )

            // Crisp ♭ / ♯ end markers positioned cleanly outside arc tips
            var flatPos = polar(arcCX, arcCY, arcR, -maxAng - 8.5)
            flatPos.y -= TonusMetrics.gaugeFlatOpticalOffsetY * s
            let sharpPos = polar(arcCX, arcCY, arcR, maxAng + 8.5)
            let endFontSize = max(TonusMetrics.gaugeEndMarkerMinSize, TonusMetrics.gaugeEndMarkerBaseSize * s)
            ctx.draw(
                ctx.resolve(
                    Text(verbatim: "♭")
                        .font(.system(size: endFontSize, weight: .bold, design: .rounded))
                        .foregroundStyle(Color.secondary.opacity(0.9))
                ),
                at: flatPos,
                anchor: .center
            )
            ctx.draw(
                ctx.resolve(
                    Text(verbatim: "♯")
                        .font(.system(size: endFontSize, weight: .bold, design: .rounded))
                        .foregroundStyle(Color.secondary.opacity(0.9))
                ),
                at: sharpPos,
                anchor: .center
            )

            // Glowing sweet-spot tolerance band
            var tolBand = Path()
            tolBand.addArc(
                center: pt(arcCX, arcCY),
                radius: arcR * s,
                startAngle: .degrees(-90 - tolAng),
                endAngle: .degrees(-90 + tolAng),
                clockwise: false
            )
            if inTune {
                ctx.drawLayer { layer in
                    layer.addFilter(.shadow(color: palette.inTuneColor.opacity(0.85), radius: 6 * s))
                    layer.stroke(tolBand, with: .color(palette.inTuneColor), style: StrokeStyle(lineWidth: 6.5 * s, lineCap: .round))
                }
            } else {
                ctx.stroke(tolBand, with: .color(palette.inTuneColor.opacity(0.55)), style: StrokeStyle(lineWidth: 4.0 * s, lineCap: .round))
            }

            // Engraved inner linear ticks (-50..+50 every 5 cents) + compressed outer zone ticks (±100, ±200)
            let innerTicks = Array(stride(from: -50, through: 50, by: 5))
            let outerTicks = [-200, -100, 100, 200]
            for centsVal in outerTicks + innerTicks {
                let ang = TunerGaugeMath.needleAngleDegrees(cents: Double(centsVal), hasSignal: true)
                let isOuterMajor = abs(centsVal) == 200
                let isLinearBoundary = abs(centsVal) == 50
                let isMajor = centsVal % 25 == 0 && abs(centsVal) <= 50 || isOuterMajor
                let isMid = centsVal % 10 == 0 && !isMajor
                let outer = polar(arcCX, arcCY, isLinearBoundary ? arcR - 7 : arcR - 11, ang)
                let inner = polar(arcCX, arcCY, arcR - (isLinearBoundary ? 31 : (isMajor ? 28 : isMid ? 21 : 17)), ang)
                var tick = Path()
                tick.move(to: inner)
                tick.addLine(to: outer)
                let color: Color = centsVal == 0
                    ? palette.inTuneColor
                    : isLinearBoundary
                        ? palette.flatIndicator.opacity(0.75)
                        : isMajor
                            ? Color.secondary.opacity(0.92)
                            : palette.borderStrong
                let lw: CGFloat = (centsVal == 0 ? 2.6 : isLinearBoundary ? 2.0 : isMajor ? 1.8 : 1.1) * s
                ctx.stroke(tick, with: .color(color), style: StrokeStyle(lineWidth: lw, lineCap: .round))

                if isMajor && centsVal != 0 {
                    let lblPos = polar(arcCX, arcCY, arcR - 41, ang)
                    let tickLabelBase = isOuterMajor ? TonusMetrics.gaugeTickLabelOuterSize : TonusMetrics.gaugeTickLabelInnerSize
                    let txt = Text(verbatim: centsVal > 0 ? "+\(centsVal)" : "\(centsVal)")
                        .font(.system(size: max(TonusMetrics.gaugeTickLabelMinSize, tickLabelBase * s), weight: centsVal == 0 ? .bold : .medium, design: .monospaced))
                        .foregroundStyle(centsVal == 0 ? palette.inTuneColor : Color.secondary.opacity(0.75))
                    ctx.draw(ctx.resolve(txt), at: lblPos, anchor: .center)
                }
            }

            }

            // Tapered rotating needle polygon rotated directly via SwiftUI GPU transform
            Canvas { ctx, size in
                let s = min(size.width / 360.0, size.height / 212.0)
                let ox = (size.width - 360.0 * s) * 0.5
                let oy = (size.height - 212.0 * s) * 0.5
                let arcCX: CGFloat = 180
                let arcCY: CGFloat = 196
                let arcR: CGFloat = 152
                let needleColor: Color = !hasSignal
                    ? Color.secondary.opacity(0.45)
                    : palette.pitchColor(cents: cents, toleranceCents: toleranceCents, inTune: inTune)

                ctx.drawLayer { layer in
                    layer.translateBy(x: ox + arcCX * s, y: oy + arcCY * s)
                    if hasSignal {
                        layer.addFilter(.shadow(color: needleColor.opacity(0.82), radius: 5.5 * s))
                    }
                    var poly = Path()
                    poly.move(to: CGPoint(x: -2.8 * s, y: -82 * s))
                    poly.addLine(to: CGPoint(x: 2.8 * s, y: -82 * s))
                    poly.addLine(to: CGPoint(x: 0.7 * s, y: (-arcR + 6) * s))
                    poly.addLine(to: CGPoint(x: -0.7 * s, y: (-arcR + 6) * s))
                    poly.closeSubpath()
                    layer.fill(poly, with: .color(needleColor.opacity(hasSignal ? 1.0 : 0.35)))

                    let tipR: CGFloat = (inTune ? 4.5 : 3.2) * s
                    let tipRect = CGRect(x: -tipR, y: (-arcR + 2) * s - tipR, width: tipR * 2, height: tipR * 2)
                    layer.fill(Path(ellipseIn: tipRect), with: .color(needleColor.opacity(hasSignal ? 1.0 : 0.35)))
                }
            }
            .rotationEffect(.degrees(needleAngleDeg), anchor: UnitPoint(x: 0.5, y: 196.0 / 212.0))
            .animation(
                hasSignal
                    ? .timingCurve(0.22, 0.78, 0.30, 1.0, duration: 0.18)
                    : .timingCurve(0.22, 1.0, 0.36, 1.0, duration: 0.42),
                value: needleAngleDeg
            )

            // Acoustic center bezel drawn cleanly above needle pivot
            Canvas { ctx, size in
                let s = min(size.width / 360.0, size.height / 212.0)
                let ox = (size.width - 360.0 * s) * 0.5
                let oy = (size.height - 212.0 * s) * 0.5
                let bezelR: CGFloat = 54 * s
                let bezelCenter = CGPoint(x: ox + 180 * s, y: oy + 152 * s)
                let bezelRect = CGRect(x: bezelCenter.x - bezelR, y: bezelCenter.y - bezelR, width: bezelR * 2, height: bezelR * 2)
                if palette.usesSystemAccent {
                    ctx.fill(Path(ellipseIn: bezelRect), with: .color(palette.cardSurface))
                }
                ctx.fill(Path(ellipseIn: bezelRect), with: .color(palette.wellTop))
                ctx.stroke(
                    Path(ellipseIn: bezelRect),
                    with: .color(inTune ? palette.inTuneColor : palette.borderSubtle),
                    lineWidth: (inTune ? 1.8 : 1.0) * s
                )
            }
        }
    }
}

extension TonusStore {
    public func localizedInputDeviceName(_ raw: String) -> String {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        let lower = trimmed.lowercased()
        // Only localize exact generic built-in port names; preserve distinct device identities
        // such as "Display Built-in Microphone" vs "Built-in Microphone".
        let isGenericBuiltIn = trimmed.isEmpty
            || lower == "microphonebuiltin"
            || lower == "built-in microphone"
        if isGenericBuiltIn {
            if lang == .en && lower == "built-in microphone" {
                return trimmed
            }
            return t("tuner", "defaultMic", fallback: "Built-in Microphone")
        }
        return raw
    }
}
