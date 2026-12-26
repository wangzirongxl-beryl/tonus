import SwiftUI
import TonusCore

public struct MetronomeView: View {
    let store: TonusStore
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.dynamicTypeSize) private var dynamicTypeSize
    @State private var showAdvanced = false
    @State private var showPerBeatEditor = false
    @State private var isEditingBpmText = false
    @State private var bpmDraftText = ""
    @FocusState private var bpmFieldFocused: Bool

    public init(store: TonusStore) {
        self.store = store
    }

    private var displayBeats: Int {
        store.activeMetroBeatCount
    }

    private var hasNonUniformBeats: Bool {
        guard store.metroAdvancedEnabled else { return false }
        let n = displayBeats
        let subs = (0..<n).map { $0 < store.beatSubdivisions.count ? store.beatSubdivisions[$0] : 1 }
        let weights = (0..<n).map { $0 < store.beatWeights.count ? store.beatWeights[$0] : 1 }
        let masks = (0..<n).map { i -> UInt8 in
            let sub = subs[i]
            let allMask: UInt8 = (1 << min(6, sub)) - 1
            let m = i < store.beatSubMasks.count ? store.beatSubMasks[i] : 0x3F
            return m & allMask
        }
        let hasCustomMask = zip(subs, masks).contains { sub, m in m != ((1 << min(6, sub)) - 1) }
        return Set(subs).count > 1 || Set(weights).count > 1 || hasCustomMask || n > 4
    }

    private var activePresetTitle: String {
        let is68 = store.timeSigNum == 6 && store.timeSigDen == 8
        if let p = TonusMetroPreset.preset(id: store.rhythmPresetId),
           p.timeSigNum == store.timeSigNum,
           p.timeSigDen == store.timeSigDen,
           (!is68 || p.compound68 == store.compound68) {
            return store.t("metronome", p.nameKey, fallback: p.nameFallback)
        }
        if is68 && store.compound68 {
            return store.t("metronome", "presetStd68", fallback: "6/8 Compound")
        }
        return store.metroPatternBadgeText
    }

    private var formattedStepBpm: String {
        let v = store.trainerStepBpm
        if abs(v - v.rounded()) < 0.01 {
            return "+\(Int(v.rounded()))"
        }
        return String(format: "+%.1f", v)
    }

    private var advancedSummary: String {
        var parts: [String] = []
        if store.isSwingEnabled && store.swingBps > 5000 {
            parts.append("\(store.t("metronome", "swing", fallback: "Swing")) \(store.swingBps / 100)%")
        }
        if store.polyEnabled {
            parts.append("\(store.polyPulses):\(displayBeats)")
        }
        if store.gapPlayBars > 0 && store.gapMuteBars > 0 {
            parts.append("\(store.t("metronome", "gapBadge", fallback: "GAP")) \(store.gapPlayBars)+\(store.gapMuteBars)")
        }
        if store.trainerEnabled {
            parts.append("\(store.t("metronome", "trainer", fallback: "BPM Ramp")) → \(Int(store.trainerTargetBpm))")
        }
        return parts.joined(separator: " · ")
    }

    private func beginBpmEdit() {
        bpmDraftText = "\(Int(store.bpm.rounded()))"
        isEditingBpmText = true
        store.isEditingBpm = true
        bpmFieldFocused = true
    }

    private func commitBpmEdit() {
        guard isEditingBpmText else { return }
        let digits = bpmDraftText.filter(\.isNumber)
        if let parsed = Double(digits), parsed.isFinite {
            store.bpm = max(20, min(300, parsed.rounded()))
            store.syncEngine()
        }
        isEditingBpmText = false
        bpmFieldFocused = false
        store.isEditingBpm = false
    }

    private func cancelBpmEdit() {
        isEditingBpmText = false
        bpmFieldFocused = false
        store.isEditingBpm = false
    }

    public var body: some View {
        GeometryReader { geo in
            let isCompact = geo.size.width < TonusMetrics.metroCompactBreakpoint
            let pad = isCompact ? TonusMetrics.spaceMD : TonusMetrics.spaceXL
            ScrollView {
                VStack(spacing: isCompact ? TonusMetrics.spaceMD : TonusMetrics.spaceLG) {
                    heroStageCard(isCompact: isCompact, containerWidth: geo.size.width)
                    controlsCard(isCompact: isCompact)
                }
                .padding(pad)
                .frame(maxWidth: .infinity)
            }
            .tonusScrollEdgeEffect()
            .frame(width: geo.size.width, height: geo.size.height)
        }
        .onAppear {
            if store.trainerEnabled || store.polyEnabled || (store.gapPlayBars > 0 && store.gapMuteBars > 0) || (store.isSwingEnabled && store.swingBps > 5000) {
                showAdvanced = true
            }
            if hasNonUniformBeats {
                showPerBeatEditor = true
            }
        }
        .onChange(of: store.rhythmPresetId) { _, _ in
            if hasNonUniformBeats {
                showPerBeatEditor = true
            }
            if store.polyEnabled || (store.gapPlayBars > 0 && store.gapMuteBars > 0) {
                showAdvanced = true
            }
        }
        .onChange(of: store.trainerEnabled) { _, on in
            if on { showAdvanced = true }
        }
        .onChange(of: store.isSwingEnabled) { _, on in
            if on && store.swingBps > 5000 { showAdvanced = true }
        }
        .onChange(of: bpmFieldFocused) { _, focused in
            if !focused && isEditingBpmText {
                commitBpmEdit()
            }
        }
        .onDisappear {
            if isEditingBpmText {
                cancelBpmEdit()
            }
        }
    }

    private func heroStageCard(isCompact: Bool, containerWidth: CGFloat) -> some View {
        let cardPad = isCompact ? TonusMetrics.spaceMD : TonusMetrics.spaceXL
        let stepperGap = isCompact ? TonusMetrics.spaceSM : TonusMetrics.metroRadialStepperGap
        let inlineRowRequiredWidth = cardPad * 2 + TonusMetrics.metroStepperWidth * 2 + stepperGap * 2 + TonusMetrics.metroRadialCompactSize + TonusMetrics.spaceMD * 2
        let stackSteppersBelow = isCompact && containerWidth < inlineRowRequiredWidth
        let ringSize = isCompact ? TonusMetrics.metroRadialCompactSize : TonusMetrics.metroRadialSize
        return TonusCard(palette: store.palette) {
            VStack(spacing: isCompact ? TonusMetrics.spaceMD : TonusMetrics.spaceLG) {
                // Top bar: Bar readout & time signature badge
                ViewThatFits(in: .horizontal) {
                    HStack {
                        Text(verbatim: "\(store.t("metronome", "bar", fallback: "Bar")) \(store.metroBarCount)")
                            .font(.callout.weight(.semibold).monospacedDigit())
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                        Spacer(minLength: TonusMetrics.spaceSM)
                        Text(verbatim: store.metroPatternBadgeText)
                            .font(.callout.weight(.semibold).monospaced())
                            .monospacedDigit()
                            .lineLimit(1)
                            .padding(.horizontal, TonusMetrics.spaceSM)
                            .padding(.vertical, TonusMetrics.spaceXXS)
                            .background(Capsule().fill(store.palette.accentSoft))
                            .foregroundStyle(store.palette.accentBright)
                    }
                    VStack(alignment: .leading, spacing: TonusMetrics.spaceXS) {
                        Text(verbatim: "\(store.t("metronome", "bar", fallback: "Bar")) \(store.metroBarCount)")
                            .font(.callout.weight(.semibold).monospacedDigit())
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                        Text(verbatim: store.metroPatternBadgeText)
                            .font(.callout.weight(.semibold).monospaced())
                            .monospacedDigit()
                            .lineLimit(1)
                            .padding(.horizontal, TonusMetrics.spaceSM)
                            .padding(.vertical, TonusMetrics.spaceXXS)
                            .background(Capsule().fill(store.palette.accentSoft))
                            .foregroundStyle(store.palette.accentBright)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }

                // 60/120 Hz Phase-Synced Radial Beat Ring wrapping the BPM hero.
                // Stack − / + below on ultra-narrow widths so the ring stays >= 208pt and 12 equally weighted beat targets never overlap.
                let decBtn = Button {
                    store.bpm = max(20, store.bpm - 1)
                    store.syncEngine()
                } label: {
                    Image(systemName: "minus")
                        .font(.headline.weight(.semibold))
                        .frame(width: TonusMetrics.metroStepperWidth, height: TonusMetrics.metroStepperWidth)
                }
                .tonusGlassButtonStyle(prominent: false)
                .help(store.t("metronome", "decreaseBpm", fallback: "Decrease BPM"))
                .accessibilityLabel(store.t("metronome", "decreaseBpm", fallback: "Decrease BPM"))

                let incBtn = Button {
                    store.bpm = min(300, store.bpm + 1)
                    store.syncEngine()
                } label: {
                    Image(systemName: "plus")
                        .font(.headline.weight(.semibold))
                        .frame(width: TonusMetrics.metroStepperWidth, height: TonusMetrics.metroStepperWidth)
                }
                .tonusGlassButtonStyle(prominent: false)
                .help(store.t("metronome", "increaseBpm", fallback: "Increase BPM"))
                .accessibilityLabel(store.t("metronome", "increaseBpm", fallback: "Increase BPM"))

                if stackSteppersBelow {
                    VStack(spacing: TonusMetrics.spaceSM) {
                        radialBeatRingStage(size: ringSize)
                        HStack(spacing: TonusMetrics.spaceXL) {
                            decBtn
                            incBtn
                        }
                    }
                    .frame(maxWidth: .infinity)
                } else {
                    HStack(spacing: stepperGap) {
                        decBtn
                        radialBeatRingStage(size: ringSize)
                        incBtn
                    }
                    .frame(maxWidth: .infinity)
                }

                // BPM slider + compact quick tempo presets (no `step:` on macOS to avoid busy AppKit tick marks)
                VStack(spacing: TonusMetrics.spaceSM) {
                    Slider(
                        value: Binding(
                            get: { store.bpm },
                            set: { val in
                                store.bpm = val.rounded()
                                store.syncEngine()
                            }
                        ),
                        in: 20...300,
                        onEditingChanged: { editing in
                            store.isEditingBpm = editing
                        }
                    )
                    .tint(store.uiTint)

                    TonusFlowLayout(
                        spacing: TonusMetrics.spaceSM,
                        lineSpacing: TonusMetrics.spaceXS,
                        alignment: .leading
                    ) {
                        Text(store.t("metronome", "presetsLabel", fallback: "Quick"))
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.tertiary)
                            .fixedSize(horizontal: true, vertical: false)
                        ForEach(TonusMetrics.metroPresetBpmValues, id: \.self) { preset in
                            let active = Int(store.bpm.rounded()) == preset
                            Button {
                                store.bpm = Double(preset)
                                store.syncEngine()
                            } label: {
                                Text(verbatim: "\(preset)")
                                    .font(.caption.weight(active ? .bold : .medium).monospacedDigit())
                                    .lineLimit(1)
                                    .padding(.horizontal, TonusMetrics.spaceSM)
                                    .padding(.vertical, TonusMetrics.spaceXS)
                                    .background(
                                        Capsule().fill(active ? store.palette.accentSoft : Color.primary.opacity(TonusMetrics.opacitySubtle * 0.45))
                                    )
                                    .foregroundStyle(active ? store.palette.accentBright : .secondary)
                            }
                            .buttonStyle(.plain)
                            .fixedSize(horizontal: true, vertical: false)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }

                // Primary transport row with keyboard hints on macOS only
                let playButton = Button {
                    store.toggleMetronome()
                } label: {
                    HStack(spacing: TonusMetrics.spaceSM) {
                        Label(
                            store.metroRunning
                                ? store.t("metronome", "stop", fallback: "Stop")
                                : store.t("metronome", "start", fallback: "Play"),
                            systemImage: store.metroRunning ? "stop.fill" : "play.fill"
                        )
                        .foregroundStyle(store.metroRunning ? store.palette.onFlatIndicator : store.palette.accentContrast)
                        .lineLimit(1)
                        #if os(macOS)
                        keycapBadge("Space", onProminent: true, isStop: store.metroRunning)
                        #endif
                    }
                    .padding(.horizontal, TonusMetrics.spaceSM)
                }
                .tonusSolidProminentButtonStyle(
                    fill: store.metroRunning ? store.palette.flatIndicator : (store.usesSystemAccent ? Color.accentColor : store.palette.accent),
                    foreground: store.metroRunning ? store.palette.onFlatIndicator : store.palette.accentContrast
                )
                .fixedSize(horizontal: true, vertical: false)
                .help(store.t("metronome", "playStopHelp", fallback: "Play or stop metronome (Space)"))

                let tapButton = Button {
                    store.tapTempo()
                } label: {
                    HStack(spacing: TonusMetrics.spaceSM) {
                        Text(store.t("metronome", "tap", fallback: "Tap"))
                            .lineLimit(1)
                        #if os(macOS)
                        keycapBadge("T", onProminent: false, isStop: false)
                        #endif
                    }
                }
                .tonusGlassButtonStyle(prominent: false)
                .fixedSize(horizontal: true, vertical: false)
                .help(store.t("metronome", "tapTempoShortcut", fallback: "Tap Tempo"))

                let resetButton = Button {
                    store.resetMetronome()
                } label: {
                    Image(systemName: "arrow.counterclockwise")
                        .frame(minWidth: TonusMetrics.spaceLG)
                        .contentShape(Rectangle())
                }
                .tonusGlassButtonStyle(prominent: false)
                .help(store.t("metronome", "resetCounterHelp", fallback: "Reset bar & beat counter"))
                .accessibilityLabel(store.t("metronome", "resetCounterHelp", fallback: "Reset bar & beat counter"))

                ViewThatFits(in: .horizontal) {
                    HStack(spacing: isCompact ? TonusMetrics.spaceSM : TonusMetrics.spaceMD) {
                        playButton
                        tapButton
                        resetButton
                    }
                    VStack(spacing: TonusMetrics.spaceSM) {
                        playButton
                        HStack(spacing: TonusMetrics.spaceSM) {
                            tapButton
                            resetButton
                        }
                    }
                }
            }
            .padding(cardPad)
        }
        .frame(maxWidth: .infinity)
    }

    private func isSecondaryMacroBeat(_ idx: Int) -> Bool {
        if store.timeSigNum == 6 && store.timeSigDen == 8 && store.compound68 {
            return store.isCompoundDottedQuarter ? idx == 1 : idx == 3
        }
        return false
    }

    private func smoothedBarPhase(nowUptime: TimeInterval) -> Double {
        let base = Double(store.metroPhaseQ16) / Double(UInt16.max)
        guard store.metroRunning && !reduceMotion else { return base }
        let rawDt = nowUptime - store.metroPhaseUpdatedAt
        let dt = min(max(0, rawDt), TonusMetrics.metroRadialExtrapolateMaxSec)
        let beatsPerBar: Double
        if store.metroAdvancedEnabled {
            let totalW = (0..<max(1, displayBeats)).reduce(0.0) { $0 + beatWeightValue($1) }
            if store.timeSigDen == 8 {
                let unitScale: Double = store.bpmReference == .quarter ? 2.0 : (store.bpmReference == .dottedQuarter ? 3.0 : 1.0)
                beatsPerBar = max(1.0, totalW / unitScale)
            } else {
                beatsPerBar = max(1.0, totalW)
            }
        } else {
            beatsPerBar = Double(max(1, displayBeats))
        }
        let advanced = base + dt * (store.bpm / 60.0) / beatsPerBar
        let wrapped = advanced - floor(advanced)
        return min(max(0, wrapped), 1)
    }

    private func subdivisionOffsetFraction(subIndex: Int, spb: Int) -> Double {
        guard spb > 1 else { return 0 }
        let swung = store.isSwingEnabled && store.swingBps > 5000 && (spb == 2 || spb == 4)
        if swung {
            let pairIdx = Double(subIndex / 2)
            let pairWidth = 2.0 / Double(spb)
            let ratio = Double(store.swingBps) / 10_000.0
            return subIndex % 2 == 0
                ? pairIdx * pairWidth
                : pairIdx * pairWidth + pairWidth * ratio
        }
        return Double(subIndex) / Double(spb)
    }

    private func beatSubdivisionCount(_ idx: Int) -> Int {
        if store.metroAdvancedEnabled && idx < store.beatSubdivisions.count {
            return Int(max(1, min(6, store.beatSubdivisions[idx])))
        }
        return Int(store.effectiveSubdivision)
    }

    private func beatWeightValue(_ idx: Int) -> Double {
        if store.metroAdvancedEnabled && idx < store.beatWeights.count {
            return Double(max(1, min(8, store.beatWeights[idx])))
        }
        return 1.0
    }

    private func beatSubMaskValue(_ idx: Int) -> UInt8 {
        if store.metroAdvancedEnabled && idx < store.beatSubMasks.count {
            return store.beatSubMasks[idx] & 0x3F
        }
        return 0x3F
    }

    private func radialBeatRingStage(size: CGFloat) -> some View {
        let beatCount = max(1, displayBeats)
        let isSmall = size < TonusMetrics.metroRadialSize
        let ringWidth = isSmall ? TonusMetrics.metroRadialRingThickness * 0.8 : TonusMetrics.metroRadialRingThickness
        let center = CGPoint(x: size * 0.5, y: size * 0.5)
        let ringInset = isSmall ? TonusMetrics.spaceXL : TonusMetrics.spaceXXL
        let ringRadius = size * 0.5 - ringInset - ringWidth * 0.5
        let heroFontSize = isSmall ? TonusMetrics.metroHeroBpmSize * 0.72 : TonusMetrics.metroHeroBpmSize
        // Keep the centered BPM hit box strictly inside the inner rim of beat accent targets.
        let bpmMaxWidth = max(
            TonusMetrics.spaceSection * 2,
            (ringRadius - TonusMetrics.metroRadialTapTargetSize * 0.5 - TonusMetrics.spaceXS) * 2
        )
        let weights = (0..<beatCount).map { beatWeightValue($0) }
        let totalWeight = max(1.0, weights.reduce(0, +))
        let spansDeg = weights.map { ($0 / totalWeight) * TonusMetrics.metroRadialFullDeg }
        var startsDeg: [Double] = []
        var accDeg = TonusMetrics.metroRadialStartDeg
        for sp in spansDeg {
            startsDeg.append(accDeg)
            accDeg += sp
        }
        let halfGap = beatCount > 1 ? TonusMetrics.metroRadialGapDeg * 0.5 : 0
        let accentArray = (0..<beatCount).map { idx -> UInt8 in
            let slot = store.accentSlot(forBeatIndex: idx)
            return slot < store.accents.count ? store.accents[slot] : 1
        }
        let gapActive = store.metroIsGapBar && store.metroRunning
        let wedgeDimScale = gapActive ? TonusMetrics.opacityMedium : 1.0

        return TimelineView(.animation(paused: !store.metroRunning || reduceMotion)) { _ in
            let phase = smoothedBarPhase(nowUptime: ProcessInfo.processInfo.systemUptime)

            ZStack {
                Canvas { ctx, canvasSize in
                    let c = CGPoint(x: canvasSize.width * 0.5, y: canvasSize.height * 0.5)
                    let r = min(canvasSize.width, canvasSize.height) * 0.5 - ringInset - ringWidth * 0.5

                    // Subtle recessed ring track
                    var track = Path()
                    track.addArc(
                        center: c,
                        radius: r,
                        startAngle: .degrees(TonusMetrics.metroRadialStartDeg),
                        endAngle: .degrees(TonusMetrics.metroRadialStartDeg + TonusMetrics.metroRadialFullDeg),
                        clockwise: false
                    )
                    ctx.stroke(
                        track,
                        with: .color(store.palette.wellBottom.opacity(TonusMetrics.opacityStrong)),
                        style: StrokeStyle(lineWidth: ringWidth + TonusMetrics.spaceXS, lineCap: .butt)
                    )

                    // Proportional Aksak beat wedges + per-beat subdivision ticks + GAP dimming
                    for idx in 0..<beatCount {
                        let wedgeStart = startsDeg[idx]
                        let wedgeSpan = spansDeg[idx]
                        let startDeg = wedgeStart + halfGap
                        let endDeg = wedgeStart + wedgeSpan - halfGap
                        let isActive = store.metroRunning && store.metroBeatIndex == idx
                        let acc = accentArray[idx]
                        let isDownbeat = idx == 0 && acc == 2
                        let isSecondary = isSecondaryMacroBeat(idx) && acc == 2 || acc == 3
                        let spb = beatSubdivisionCount(idx)
                        let subMask = beatSubMaskValue(idx)

                        var arc = Path()
                        arc.addArc(
                            center: c,
                            radius: r,
                            startAngle: .degrees(startDeg),
                            endAngle: .degrees(endDeg),
                            clockwise: false
                        )

                        if acc == 0 || (subMask & 0x01) == 0 && acc != 0 && store.metroAdvancedEnabled {
                            // Hollow muted main-beat wedge
                            ctx.stroke(
                                arc,
                                with: .color(Color.secondary.opacity(TonusMetrics.opacityMedium * wedgeDimScale)),
                                style: StrokeStyle(
                                    lineWidth: TonusMetrics.strokeThin,
                                    lineCap: .round,
                                    dash: [TonusMetrics.metroRadialDashOn, TonusMetrics.metroRadialDashOff]
                                )
                            )
                        } else {
                            let wedgeColor: Color
                            if isDownbeat {
                                wedgeColor = (isActive
                                    ? TonusStudioColor.rootRingAmber
                                    : TonusStudioColor.rootRingAmber.opacity(TonusMetrics.opacityMedium)).opacity(wedgeDimScale)
                            } else if isSecondary {
                                wedgeColor = (isActive
                                    ? store.palette.accentBright
                                    : store.palette.accent.opacity(TonusMetrics.opacityMedium)).opacity(wedgeDimScale)
                            } else if acc == 2 {
                                wedgeColor = (isActive
                                    ? store.palette.accentBright
                                    : store.palette.accent.opacity(TonusMetrics.opacitySoft * 1.4)).opacity(wedgeDimScale)
                            } else {
                                wedgeColor = (isActive
                                    ? store.palette.accentBright.opacity(TonusMetrics.opacityStrong)
                                    : Color.primary.opacity(TonusMetrics.opacitySubtle)).opacity(wedgeDimScale)
                            }

                            if isActive && !gapActive {
                                var glowCtx = ctx
                                glowCtx.addFilter(.blur(radius: TonusMetrics.pulseGlowBlur))
                                glowCtx.stroke(
                                    arc,
                                    with: .color((isDownbeat ? TonusStudioColor.rootRingAmber : store.palette.accentBright).opacity(TonusMetrics.opacityStrong)),
                                    style: StrokeStyle(lineWidth: ringWidth + TonusMetrics.metroRadialActiveBoost, lineCap: .butt)
                                )
                            }

                            ctx.stroke(
                                arc,
                                with: .color(wedgeColor),
                                style: StrokeStyle(
                                    lineWidth: isActive ? ringWidth + TonusMetrics.metroRadialActiveBoost : ringWidth,
                                    lineCap: .butt
                                )
                            )
                        }

                        // Per-beat subdivision ticks (respecting beatSubMasks + swing)
                        if spb > 1 {
                            let innerTickBase = r + ringWidth * 0.5 + TonusMetrics.spaceXS
                            for sub in 1..<spb {
                                let frac = subdivisionOffsetFraction(subIndex: sub, spb: spb)
                                let tickDeg = wedgeStart + frac * wedgeSpan
                                let rad = tickDeg * .pi / TonusMetrics.metroRadialHalfTurnDeg
                                let isSwungOdd = store.isSwingEnabled && store.swingBps > 5000 && sub % 2 == 1
                                let slotOn = (subMask & (1 << UInt8(sub))) != 0
                                let len = (isSwungOdd && slotOn) ? TonusMetrics.metroRadialTickLengthMajor : TonusMetrics.metroRadialTickLengthMinor
                                let p0 = CGPoint(x: c.x + cos(rad) * innerTickBase, y: c.y + sin(rad) * innerTickBase)
                                let p1 = CGPoint(x: c.x + cos(rad) * (innerTickBase + len), y: c.y + sin(rad) * (innerTickBase + len))
                                var tick = Path()
                                tick.move(to: p0)
                                tick.addLine(to: p1)
                                let tickColor: Color = if !slotOn {
                                    Color.secondary.opacity(TonusMetrics.opacitySoft * wedgeDimScale)
                                } else if isSwungOdd {
                                    TonusStudioColor.rootRingAmber.opacity(TonusMetrics.opacityStrong * wedgeDimScale)
                                } else {
                                    Color.secondary.opacity(TonusMetrics.opacityMedium * wedgeDimScale)
                                }
                                ctx.stroke(
                                    tick,
                                    with: .color(tickColor),
                                    style: StrokeStyle(lineWidth: TonusMetrics.metroRadialTickWidth, lineCap: .round)
                                )
                            }
                        }
                    }

                    // Concentric inner polyrhythm ring (Track B pulses synced to bar phase)
                    if store.polyEnabled {
                        let innerR = r - TonusMetrics.metroInnerPolyRadiusInset
                        var polyTrack = Path()
                        polyTrack.addArc(
                            center: c,
                            radius: innerR,
                            startAngle: .degrees(TonusMetrics.metroRadialStartDeg),
                            endAngle: .degrees(TonusMetrics.metroRadialStartDeg + TonusMetrics.metroRadialFullDeg),
                            clockwise: false
                        )
                        ctx.stroke(
                            polyTrack,
                            with: .color(store.palette.accent.opacity(TonusMetrics.opacitySoft * wedgeDimScale)),
                            style: StrokeStyle(lineWidth: TonusMetrics.metroInnerPolyRingWidth, lineCap: .round)
                        )
                        let pulses = max(1, Int(store.polyPulses))
                        let activePolyIdx = Int(floor(phase * Double(pulses))) % pulses
                        for pi in 0..<pulses {
                            let pDeg = TonusMetrics.metroRadialStartDeg + (Double(pi) / Double(pulses)) * TonusMetrics.metroRadialFullDeg
                            let pRad = pDeg * .pi / TonusMetrics.metroRadialHalfTurnDeg
                            let pt = CGPoint(x: c.x + cos(pRad) * innerR, y: c.y + sin(pRad) * innerR)
                            let isPolyLead = store.metroRunning && !gapActive && pi == activePolyIdx
                            let d = isPolyLead ? TonusMetrics.metroInnerPolyLeadDiameter : TonusMetrics.metroInnerPolyDotDiameter
                            let dotColor = isPolyLead
                                ? store.palette.flatIndicator
                                : (pi == 0 ? TonusStudioColor.rootRingAmber : store.palette.accentBright).opacity(TonusMetrics.opacityStrong * wedgeDimScale)
                            ctx.fill(
                                Path(ellipseIn: CGRect(x: pt.x - d * 0.5, y: pt.y - d * 0.5, width: d, height: d)),
                                with: .color(dotColor)
                            )
                        }
                    }

                    // Fixed 12-o'clock Beat-1 anchor gem
                    let anchorAngle = TonusMetrics.metroRadialStartDeg * .pi / TonusMetrics.metroRadialHalfTurnDeg
                    let anchorR = r + ringWidth * 0.5 + TonusMetrics.metroRadialTickRadiusOffset
                    let anchorPt = CGPoint(x: c.x + cos(anchorAngle) * anchorR, y: c.y + sin(anchorAngle) * anchorR)
                    let ad = TonusMetrics.metroRadialAnchorDiameter
                    let anchorColor = accentArray[0] == 0
                        ? Color.secondary.opacity(TonusMetrics.opacityMedium)
                        : TonusStudioColor.rootRingAmber
                    ctx.fill(
                        Path(ellipseIn: CGRect(x: anchorPt.x - ad * 0.5, y: anchorPt.y - ad * 0.5, width: ad, height: ad)),
                        with: .color(anchorColor.opacity(wedgeDimScale))
                    )

                    // Continuous phase-synced sweep trail & leading dot (hidden under Reduce Motion)
                    if store.metroRunning && !reduceMotion {
                        let headDeg = TonusMetrics.metroRadialStartDeg + phase * TonusMetrics.metroRadialFullDeg
                        let segCount = TonusMetrics.metroRadialTrailSegments
                        let trailSpan = TonusMetrics.metroRadialTrailDeg
                        for seg in 0..<segCount {
                            let u0 = Double(seg) / Double(segCount)
                            let u1 = Double(seg + 1) / Double(segCount)
                            let a0 = headDeg - trailSpan * (1 - u0)
                            let a1 = headDeg - trailSpan * (1 - u1)
                            var tArc = Path()
                            tArc.addArc(
                                center: c,
                                radius: r,
                                startAngle: .degrees(a0),
                                endAngle: .degrees(a1),
                                clockwise: false
                            )
                            let alpha = u1 * u1 * TonusMetrics.opacityStrong * (gapActive ? TonusMetrics.opacityMedium : 1.0)
                            let sweepColor = store.metroBeatIndex == 0 && accentArray[0] == 2
                                ? TonusStudioColor.rootRingAmber
                                : store.palette.accentBright
                            ctx.stroke(
                                tArc,
                                with: .color(sweepColor.opacity(alpha)),
                                style: StrokeStyle(lineWidth: ringWidth, lineCap: .butt)
                            )
                        }

                        let hRad = headDeg * .pi / TonusMetrics.metroRadialHalfTurnDeg
                        let dotPt = CGPoint(x: c.x + cos(hRad) * r, y: c.y + sin(hRad) * r)
                        let kd = TonusMetrics.metroRadialKnobDiameter
                        ctx.fill(
                            Path(ellipseIn: CGRect(x: dotPt.x - kd * 0.5, y: dotPt.y - kd * 0.5, width: kd, height: kd)),
                            with: .color(gapActive ? Color.secondary.opacity(TonusMetrics.opacityStrong) : Color.white)
                        )
                    }
                }
                .frame(width: size, height: size)

                // Interactive wedge beat buttons at weighted midpoints to cycle accent (2 -> 1 -> 0 -> 2)
                ForEach(0..<beatCount, id: \.self) { idx in
                    let isActive = store.metroRunning && store.metroBeatIndex == idx
                    let acc = accentArray[idx]
                    let midDeg = startsDeg[idx] + spansDeg[idx] * 0.5
                    let rad = midDeg * .pi / TonusMetrics.metroRadialHalfTurnDeg
                    let x = center.x + cos(rad) * ringRadius
                    let y = center.y + sin(rad) * ringRadius

                    Button {
                        store.cycleAccent(atBeatIndex: idx)
                    } label: {
                        Text(verbatim: "\(idx + 1)")
                            .font(.caption.weight(.bold).monospacedDigit())
                            .foregroundStyle(
                                isActive && !gapActive
                                    ? (idx == 0 && acc == 2 ? TonusStudioColor.pegSoundingText : store.palette.accentContrast)
                                    : (acc == 0 ? Color.secondary.opacity(TonusMetrics.opacityMedium) : .primary)
                            )
                            .frame(width: TonusMetrics.metroRadialTapTargetSize, height: TonusMetrics.metroRadialTapTargetSize)
                            .contentShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .position(x: x, y: y)
                    .help(store.t("metronome", "beatWedgeHelp", fallback: "Click to cycle Accent / Normal / Mute"))
                    .accessibilityLabel("\(store.t("metronome", "beatLabel", fallback: "Beat")) \(idx + 1)")
                    .accessibilityValue(
                        acc == 2
                            ? store.t("metronome", "accentVal", fallback: "Accent")
                            : (acc == 1 || acc == 3
                                ? store.t("metronome", "normalVal", fallback: "Normal")
                                : store.t("metronome", "mutedVal", fallback: "Muted"))
                    )
                }

                // Centered click-to-type BPM hero
                VStack(spacing: TonusMetrics.spaceXXS) {
                    if isEditingBpmText {
                        TextField("BPM", text: $bpmDraftText)
                            .textFieldStyle(.plain)
                            .font(.system(size: heroFontSize, weight: .bold, design: .rounded).monospacedDigit())
                            .multilineTextAlignment(.center)
                            .frame(maxWidth: min(size * 0.56, bpmMaxWidth))
                            .focused($bpmFieldFocused)
                            .onSubmit { commitBpmEdit() }
                            .onKeyPress(.escape) {
                                cancelBpmEdit()
                                return .handled
                            }
                            .background(
                                RoundedRectangle(cornerRadius: TonusMetrics.radiusSM, style: .continuous)
                                    .fill(store.palette.wellTop)
                            )
                            .overlay(
                                RoundedRectangle(cornerRadius: TonusMetrics.radiusSM, style: .continuous)
                                    .strokeBorder(store.palette.accentBright, lineWidth: TonusMetrics.strokeThin)
                            )
                    } else {
                        Button {
                            beginBpmEdit()
                        } label: {
                            Text(verbatim: "\(Int(store.bpm.rounded()))")
                                .font(.system(size: heroFontSize, weight: .bold, design: .rounded).monospacedDigit())
                                .foregroundStyle(.primary)
                                .lineLimit(1)
                                .minimumScaleFactor(0.60)
                                .frame(maxWidth: min(size * 0.56, bpmMaxWidth))
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .help(store.t("metronome", "editBpmHint", fallback: "Click to type BPM (20–300)"))
                        .accessibilityLabel("\(Int(store.bpm.rounded())) BPM")
                        .accessibilityHint(store.t("metronome", "editBpmHint", fallback: "Click to type BPM (20–300)"))
                    }
                    HStack(spacing: TonusMetrics.spaceXS) {
                        Text(verbatim: "BPM")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.secondary)
                        if store.isSwingEnabled && store.swingBps > 5000 {
                            Text(verbatim: "· \(store.swingBps / 100)%")
                                .font(.caption2.weight(.semibold).monospacedDigit())
                                .foregroundStyle(TonusStudioColor.rootRingAmber)
                        }
                    }
                    if gapActive {
                        Text(store.t("metronome", "gapBadge", fallback: "GAP"))
                            .font(.system(size: TonusMetrics.metroGapBadgeFontSize, weight: .bold, design: .monospaced))
                            .padding(.horizontal, TonusMetrics.spaceSM)
                            .padding(.vertical, TonusMetrics.spaceXXS)
                            .background(Capsule().fill(store.palette.flatIndicator.opacity(TonusMetrics.opacitySoft)))
                            .foregroundStyle(store.palette.flatIndicator)
                    }
                }
            }
            .frame(width: size, height: size)
        }
        .frame(width: size, height: size)
    }

    private func keycapBadge(_ key: String, onProminent: Bool, isStop: Bool = false) -> some View {
        let fg: Color = onProminent ? (isStop ? store.palette.onFlatIndicator : store.palette.accentContrast) : .secondary
        return Text(verbatim: key)
            .font(.caption2.weight(.semibold).monospaced())
            .padding(.horizontal, TonusMetrics.spaceXS)
            .padding(.vertical, TonusMetrics.spaceXXS)
            .frame(minWidth: TonusMetrics.keycapMinWidth)
            .background(
                RoundedRectangle(cornerRadius: TonusMetrics.radiusXS, style: .continuous)
                    .fill(onProminent ? Color.black.opacity(TonusMetrics.opacitySubtle) : Color.primary.opacity(TonusMetrics.opacitySubtle * 0.65))
            )
            .foregroundStyle(fg)
    }

    private func controlsCard(isCompact: Bool) -> some View {
        TonusCard(palette: store.palette) {
            VStack(alignment: .leading, spacing: TonusMetrics.spaceMD) {
                controlRow(store.t("metronome", "signature", fallback: "Signature"), isCompact: isCompact) {
                    Picker(store.t("metronome", "signature", fallback: "Signature"), selection: Binding(
                        get: { "\(store.timeSigNum)/\(store.timeSigDen)" },
                        set: { val in
                            let parts = val.split(separator: "/")
                            if parts.count == 2, let n = Int(parts[0]), let d = Int(parts[1]) {
                                store.setMetroStandardSignature(num: UInt8(n), den: UInt8(d))
                            }
                        }
                    )) {
                        Text(verbatim: "2/4").tag("2/4")
                        Text(verbatim: "3/4").tag("3/4")
                        Text(verbatim: "4/4").tag("4/4")
                        Text(verbatim: "6/8").tag("6/8")
                    }
                    .pickerStyle(.segmented)
                    .labelsHidden()
                }

                controlRow(store.t("metronome", "rhythmPreset", fallback: "Rhythm"), isCompact: isCompact) {
                    Menu {
                        ForEach(TonusMetroPresetCategory.allCases) { cat in
                            let items = TonusMetroPreset.catalog.filter { $0.category == cat }
                            Section(store.t("metronome", cat.titleKey, fallback: cat.titleFallback)) {
                                ForEach(items) { preset in
                                    Button {
                                        store.applyMetroPreset(preset)
                                    } label: {
                                        if store.rhythmPresetId == preset.id {
                                            Label(
                                                store.t("metronome", preset.nameKey, fallback: preset.nameFallback),
                                                systemImage: "checkmark"
                                            )
                                        } else {
                                            Text(store.t("metronome", preset.nameKey, fallback: preset.nameFallback))
                                        }
                                    }
                                }
                            }
                        }
                    } label: {
                        HStack(spacing: TonusMetrics.spaceXS) {
                            Text(activePresetTitle)
                                .font(.subheadline.weight(.medium))
                                .lineLimit(1)
                            Spacer()
                        }
                    }
                    .menuStyle(.button)
                    .help(store.t("metronome", "rhythmPreset", fallback: "Rhythm"))
                }

                if store.timeSigNum == 6 && store.timeSigDen == 8 {
                    Toggle(store.t("metronome", "compound68", fallback: "6/8 Compound [3+3]"), isOn: Binding(
                        get: { store.compound68 },
                        set: { val in
                            store.compound68 = val
                            store.syncEngine()
                        }
                    ))
                    .tonusSwitchToggle(tint: store.uiTint)

                    controlRow(store.t("metronome", "reference", fallback: "Reference"), isCompact: isCompact) {
                        let refSelection = Binding(
                            get: { store.bpmReference },
                            set: { val in
                                store.bpmReference = val
                                store.syncEngine()
                            }
                        )
                        ViewThatFits(in: .horizontal) {
                            Picker(store.t("metronome", "reference", fallback: "Reference"), selection: refSelection) {
                                Text(store.t("metronome", "bpmRefDottedQuarter", fallback: "Dotted Quarter")).tag(TonusBpmRef.dottedQuarter)
                                Text(store.t("metronome", "bpmRefEighth", fallback: "Eighth Note")).tag(TonusBpmRef.eighth)
                            }
                            .pickerStyle(.segmented)
                            .labelsHidden()
                            .fixedSize(horizontal: true, vertical: false)

                            Picker(store.t("metronome", "reference", fallback: "Reference"), selection: refSelection) {
                                Text(store.t("metronome", "bpmRefDottedQuarter", fallback: "Dotted Quarter")).tag(TonusBpmRef.dottedQuarter)
                                Text(store.t("metronome", "bpmRefEighth", fallback: "Eighth Note")).tag(TonusBpmRef.eighth)
                            }
                            .pickerStyle(.menu)
                        }
                    }
                }

                controlRow(store.t("metronome", "sound", fallback: "Click"), isCompact: isCompact) {
                    Picker(store.t("metronome", "sound", fallback: "Click"), selection: Binding(
                        get: { store.metroVoice },
                        set: { val in
                            store.metroVoice = val
                            store.syncEngine()
                        }
                    )) {
                        Text(store.t("metronome", "soundWood", fallback: "Wood")).tag(TonusMetroVoice.wood)
                        Text(store.t("metronome", "soundDigital", fallback: "Digital")).tag(TonusMetroVoice.digital)
                        Text(store.t("metronome", "soundRim", fallback: "Rim")).tag(TonusMetroVoice.rim)
                    }
                    .pickerStyle(.segmented)
                    .labelsHidden()
                }

                controlRow(store.t("practice", "metroVolume", fallback: "Click Vol"), isCompact: isCompact) {
                    HStack(spacing: TonusMetrics.spaceSM) {
                        Button {
                            store.toggleMetroMute()
                        } label: {
                            let pct = Int((store.metroVolume * 100.0).rounded())
                            Image(systemName: store.metroVolume <= 0.01 ? "speaker.slash.fill" : (pct < 50 ? "speaker.wave.1.fill" : "speaker.wave.2.fill"))
                                .font(.caption)
                                .foregroundStyle(store.metroVolume <= 0.01 ? .secondary : store.palette.accentBright)
                                .frame(width: TonusMetrics.mixIconBtnSize, height: TonusMetrics.mixIconBtnSize)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .help(store.t("practice", "muteClickHelp", fallback: "Mute or restore metronome click"))
                        .accessibilityLabel(store.t("practice", "metroVolume", fallback: "Click Vol"))

                        Slider(
                            value: Binding(
                                get: { store.metroVolume },
                                set: { store.setMetroVolume($0, persist: false) }
                            ),
                            in: 0...1,
                            onEditingChanged: { editing in
                                if !editing { store.saveState() }
                            }
                        )
                        .controlSize(.small)
                        .tint(store.uiTint)
                        .accessibilityLabel(store.t("practice", "metroVolume", fallback: "Click Vol"))

                        Text(verbatim: "\(Int((store.metroVolume * 100.0).rounded()))%")
                            .font(.caption.weight(.medium).monospacedDigit())
                            .foregroundStyle(.secondary)
                            .frame(minWidth: TonusMetrics.mixPctMinWidth, alignment: .trailing)
                    }
                }

                VStack(alignment: .leading, spacing: TonusMetrics.spaceXS) {
                    controlRow(store.t("metronome", "subdivide", fallback: "Sub"), isCompact: isCompact) {
                        Picker(store.t("metronome", "subdivide", fallback: "Sub"), selection: Binding(
                            get: { store.effectiveSubdivision },
                            set: { val in
                                guard !store.isCompoundDottedQuarter else { return }
                                store.subdivision = val
                                store.ensureAdvancedBeatArrays()
                                store.beatSubdivisions = Array(repeating: val, count: store.beatSubdivisions.count)
                                store.beatSubMasks = Array(repeating: 0x3F, count: store.beatSubMasks.count)
                                store.syncEngine()
                            }
                        )) {
                            Text(store.t("metronome", "subQuarter", fallback: "1/4")).tag(UInt8(1))
                            Text(store.t("metronome", "subEighth", fallback: "1/8")).tag(UInt8(2))
                            Text(store.t("metronome", "subTriplet", fallback: "Trip")).tag(UInt8(3))
                            Text(store.t("metronome", "subSixteenth", fallback: "1/16")).tag(UInt8(4))
                        }
                        .pickerStyle(.segmented)
                        .labelsHidden()
                        .disabled(store.isCompoundDottedQuarter)
                    }

                    if store.isCompoundDottedQuarter {
                        Text(store.t("metronome", "subLockedCompound", fallback: "Auto-locked to 3 eighth notes per dotted-quarter beat in 6/8 [3+3]."))
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }

                DisclosureGroup(isExpanded: $showPerBeatEditor) {
                    perBeatEditorBody
                } label: {
                    HStack(spacing: TonusMetrics.spaceSM) {
                        Text(store.t("metronome", "perBeatEditor", fallback: "Per-Beat Editor"))
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(.primary)
                        if hasNonUniformBeats {
                            Text(verbatim: store.metroPatternBadgeText)
                                .font(.caption.monospaced())
                                .monospacedDigit()
                                .foregroundStyle(store.palette.accentBright)
                        }
                        Spacer()
                    }
                }

                DisclosureGroup(isExpanded: $showAdvanced) {
                    VStack(alignment: .leading, spacing: TonusMetrics.spaceMD) {
                        // Swing section (slider hidden when inactive to avoid stranded thumb)
                        if store.isSwingEnabled {
                            HStack(spacing: TonusMetrics.spaceMD) {
                                Text(verbatim: "\(store.t("metronome", "swing", fallback: "Swing")) \(store.swingBps / 100)%")
                                    .font(.subheadline.monospacedDigit())
                                    .foregroundStyle(.primary)
                                Slider(
                                    value: Binding(
                                        get: { Double(store.swingBps) },
                                        set: { val in
                                            store.swingBps = UInt16((val / 100.0).rounded() * 100.0)
                                            store.syncEngine()
                                        }
                                    ),
                                    in: 5000...7500
                                )
                                .tint(store.uiTint)
                            }
                        } else {
                            HStack(spacing: TonusMetrics.spaceSM) {
                                Text(store.t("metronome", "swing", fallback: "Swing"))
                                    .font(.subheadline)
                                    .foregroundStyle(.secondary)
                                Spacer(minLength: TonusMetrics.spaceXS)
                                Text(
                                    store.isCompoundDottedQuarter
                                        ? store.t("metronome", "swingLockedCompound", fallback: "Swing applies to 1/8 and 1/16 subdivisions (inactive in compound dotted-quarter mode).")
                                        : store.t("metronome", "swingHintEighth", fallback: "Select 1/8 or 1/16 subdivision to enable swing.")
                                )
                                .font(.caption)
                                .foregroundStyle(.tertiary)
                                .multilineTextAlignment(.trailing)
                            }
                        }

                        // Polyrhythm (Track B cross-rhythm)
                        VStack(alignment: .leading, spacing: TonusMetrics.spaceSM) {
                            HStack {
                                Text(store.t("metronome", "polyrhythm", fallback: "Polyrhythm"))
                                    .font(.subheadline.weight(.semibold))
                                Spacer()
                                Toggle(store.t("metronome", "polyrhythm", fallback: "Polyrhythm"), isOn: Binding(
                                    get: { store.polyEnabled },
                                    set: { on in
                                        store.ensureAdvancedBeatArrays()
                                        store.polyEnabled = on
                                        store.metroAdvancedEnabled = on || hasNonUniformBeats || (store.gapPlayBars > 0 && store.gapMuteBars > 0) || store.subAccentLevel > 0
                                        store.syncEngine()
                                    }
                                ))
                                .labelsHidden()
                                .tonusSwitchToggle(tint: store.uiTint, expands: false)
                                .help(store.t("metronome", "polyEnabledHelp", fallback: "Toggle cross-rhythm lane B"))
                            }
                            if store.polyEnabled {
                                let polyChips = TonusFlowLayout(spacing: TonusMetrics.spaceXS, lineSpacing: TonusMetrics.spaceXS) {
                                    ForEach([(3, 2), (4, 3), (5, 4), (5, 3)], id: \.0) { pair in
                                        let active = Int(store.polyPulses) == pair.0 && displayBeats == pair.1
                                        Button {
                                            store.timeSigNum = UInt8(pair.1)
                                            store.timeSigDen = 4
                                            store.beatWeights = Array(repeating: 1, count: pair.1)
                                            store.beatSubdivisions = Array(repeating: 1, count: pair.1)
                                            store.beatSubMasks = Array(repeating: 0x3F, count: pair.1)
                                            store.accents = (0..<pair.1).map { $0 == 0 ? 2 : 1 }
                                            store.polyPulses = UInt8(pair.0)
                                            store.polyEnabled = true
                                            store.metroAdvancedEnabled = true
                                            store.syncEngine()
                                        } label: {
                                            Text(verbatim: "\(pair.0):\(pair.1)")
                                                .font(.caption.weight(active ? .bold : .medium).monospacedDigit())
                                                .frame(minWidth: TonusMetrics.metroPolyChipMinWidth, minHeight: TonusMetrics.controlHeightMac - TonusMetrics.spaceXS)
                                                .background(Capsule().fill(active ? store.palette.accentSoft : Color.primary.opacity(TonusMetrics.opacitySubtle * 0.45)))
                                                .foregroundStyle(active ? store.palette.accentBright : .secondary)
                                        }
                                        .buttonStyle(.plain)
                                    }
                                }
                                let polyStepper = Stepper(value: Binding(
                                    get: { Int(store.polyPulses) },
                                    set: { v in
                                        store.ensureAdvancedBeatArrays()
                                        store.polyPulses = UInt8(max(1, min(12, v)))
                                        store.metroAdvancedEnabled = true
                                        store.syncEngine()
                                    }
                                ), in: 1...12) {
                                    Text(verbatim: "\(store.t("metronome", "polyPulses", fallback: "Pulses")) \(store.polyPulses)")
                                        .font(.subheadline.monospacedDigit())
                                }
                                .fixedSize()
                                ViewThatFits(in: .horizontal) {
                                    HStack(spacing: TonusMetrics.spaceSM) {
                                        polyChips
                                        Spacer(minLength: TonusMetrics.spaceSM)
                                        polyStepper
                                    }
                                    VStack(alignment: .leading, spacing: TonusMetrics.spaceSM) {
                                        polyChips
                                        polyStepper
                                    }
                                }
                                controlRow(store.t("metronome", "polyVoice", fallback: "Cross Voice"), isCompact: isCompact) {
                                    let pvSelection = Binding(
                                        get: { store.polyVoice },
                                        set: { v in
                                            store.polyVoice = v
                                            store.syncEngine()
                                        }
                                    )
                                    ViewThatFits(in: .horizontal) {
                                        Picker(store.t("metronome", "polyVoice", fallback: "Cross Voice"), selection: pvSelection) {
                                            Text(store.t("metronome", "soundWood", fallback: "Wood")).tag(UInt8(0))
                                            Text(store.t("metronome", "soundDigital", fallback: "Beep")).tag(UInt8(1))
                                            Text(store.t("metronome", "soundRim", fallback: "Rim")).tag(UInt8(2))
                                            Text(store.t("metronome", "polyVoiceClave", fallback: "Clave")).tag(UInt8(3))
                                        }
                                        .pickerStyle(.segmented)
                                        .labelsHidden()
                                        .fixedSize(horizontal: true, vertical: false)

                                        Picker(store.t("metronome", "polyVoice", fallback: "Cross Voice"), selection: pvSelection) {
                                            Text(store.t("metronome", "soundWood", fallback: "Wood")).tag(UInt8(0))
                                            Text(store.t("metronome", "soundDigital", fallback: "Beep")).tag(UInt8(1))
                                            Text(store.t("metronome", "soundRim", fallback: "Rim")).tag(UInt8(2))
                                            Text(store.t("metronome", "polyVoiceClave", fallback: "Clave")).tag(UInt8(3))
                                        }
                                        .pickerStyle(.menu)
                                    }
                                }
                            }
                        }

                        // Gap Drill (play N bars, mute M bars)
                        VStack(alignment: .leading, spacing: TonusMetrics.spaceSM) {
                            HStack {
                                Text(store.t("metronome", "gapDrill", fallback: "Gap Drill"))
                                    .font(.subheadline.weight(.semibold))
                                Spacer()
                                Toggle(store.t("metronome", "gapDrill", fallback: "Gap Drill"), isOn: Binding(
                                    get: { store.gapPlayBars > 0 && store.gapMuteBars > 0 },
                                    set: { on in
                                        store.ensureAdvancedBeatArrays()
                                        if on {
                                            if store.gapPlayBars == 0 { store.gapPlayBars = 3 }
                                            if store.gapMuteBars == 0 { store.gapMuteBars = 1 }
                                            store.metroAdvancedEnabled = true
                                        } else {
                                            store.gapPlayBars = 0
                                            store.gapMuteBars = 0
                                            store.metroIsGapBar = false
                                            store.metroAdvancedEnabled = store.polyEnabled || hasNonUniformBeats || store.subAccentLevel > 0
                                        }
                                        store.syncEngine()
                                    }
                                ))
                                .labelsHidden()
                                .tonusSwitchToggle(tint: store.uiTint, expands: false)
                            }
                            if store.gapPlayBars > 0 && store.gapMuteBars > 0 {
                                let playStepper = Stepper(value: Binding(
                                    get: { Int(store.gapPlayBars) },
                                    set: { v in
                                        store.gapPlayBars = UInt8(max(1, min(16, v)))
                                        store.metroAdvancedEnabled = true
                                        store.syncEngine()
                                    }
                                ), in: 1...16) {
                                    Text(verbatim: "\(store.t("metronome", "gapPlayBars", fallback: "Play Bars")): \(store.gapPlayBars)")
                                        .font(.subheadline.monospacedDigit())
                                        .lineLimit(1)
                                }
                                let muteStepper = Stepper(value: Binding(
                                    get: { Int(store.gapMuteBars) },
                                    set: { v in
                                        store.gapMuteBars = UInt8(max(1, min(8, v)))
                                        store.metroAdvancedEnabled = true
                                        store.syncEngine()
                                    }
                                ), in: 1...8) {
                                    Text(verbatim: "\(store.t("metronome", "gapMuteBars", fallback: "Mute Bars")): \(store.gapMuteBars)")
                                        .font(.subheadline.monospacedDigit())
                                        .lineLimit(1)
                                }
                                ViewThatFits(in: .horizontal) {
                                    HStack(spacing: TonusMetrics.spaceXL) {
                                        playStepper
                                        muteStepper
                                    }
                                    VStack(alignment: .leading, spacing: TonusMetrics.spaceSM) {
                                        playStepper
                                        muteStepper
                                    }
                                }
                            }
                        }

                        // BPM Ramp section (unified naming)
                        HStack(spacing: TonusMetrics.spaceMD) {
                            VStack(alignment: .leading, spacing: TonusMetrics.spaceXXS) {
                                Text(store.t("metronome", "trainer", fallback: "BPM Ramp"))
                                    .font(.subheadline.weight(.semibold))
                                if !store.trainerEnabled {
                                    Text(store.t("metronome", "trainerDesc", fallback: "Step BPM every N bars up to target"))
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                            }
                            Spacer(minLength: TonusMetrics.spaceSM)
                            Toggle(store.t("metronome", "trainer", fallback: "BPM Ramp"), isOn: Binding(
                                get: { store.trainerEnabled },
                                set: { val in
                                    store.trainerEnabled = val
                                    store.syncEngine()
                                }
                            ))
                            .labelsHidden()
                            .tonusSwitchToggle(tint: store.uiTint, expands: false)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)

                        if store.trainerEnabled {
                            HStack {
                                Text(verbatim: "\(store.t("metronome", "target", fallback: "Target")) \(Int(store.trainerTargetBpm)) BPM")
                                    .font(.subheadline.monospacedDigit())
                                Slider(
                                    value: Binding(
                                        get: { store.trainerTargetBpm },
                                        set: { store.trainerTargetBpm = ($0 / 2.0).rounded() * 2.0; store.syncEngine() }
                                    ),
                                    in: 40...300
                                )
                                .tint(store.uiTint)
                            }
                            ViewThatFits(in: .horizontal) {
                                HStack(spacing: TonusMetrics.spaceXL) {
                                    rampStepBpmStepper
                                    rampBarsPerStepStepper
                                }
                                VStack(alignment: .leading, spacing: TonusMetrics.spaceSM) {
                                    rampStepBpmStepper
                                    rampBarsPerStepStepper
                                }
                            }
                            let unitWord = store.trainerBarsPerStep == 1
                                ? store.t("metronome", "barSingular", fallback: "bar")
                                : store.t("metronome", "barPlural", fallback: "bars")
                            Text(verbatim: "\(formattedStepBpm) BPM · \(store.t("metronome", "everyLabel", fallback: "Every")) \(store.trainerBarsPerStep) \(unitWord)")
                                .font(.caption.monospacedDigit())
                                .foregroundStyle(.secondary)
                        }
                    }
                    .padding(.top, TonusMetrics.spaceSM)
                } label: {
                    HStack(spacing: TonusMetrics.spaceSM) {
                        Text(store.t("metronome", "advanced", fallback: "Advanced"))
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(.primary)
                        if !advancedSummary.isEmpty {
                            Text(verbatim: advancedSummary)
                                .font(.caption.monospacedDigit())
                                .foregroundStyle(store.palette.accentBright)
                        }
                        Spacer()
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(isCompact ? TonusMetrics.spaceMD : TonusMetrics.spaceXL)
        }
        .frame(maxWidth: .infinity)
    }

    private var perBeatEditorBody: some View {
        VStack(alignment: .leading, spacing: TonusMetrics.spaceSM) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(alignment: .top, spacing: TonusMetrics.spaceSM) {
                    ForEach(0..<displayBeats, id: \.self) { idx in
                        perBeatColumn(idx: idx)
                    }
                }
            }
            .tonusHorizontalScrollFade()
            Toggle(store.t("metronome", "offbeatLoud", fallback: "Full-level off-beats"), isOn: Binding(
                get: { store.subAccentLevel == 1 },
                set: { on in
                    store.metroAdvancedEnabled = true
                    store.subAccentLevel = on ? 1 : 0
                    store.syncEngine()
                }
            ))
            .tonusSwitchToggle(tint: store.uiTint, compact: true)
            .controlSize(.small)
        }
        .padding(.top, TonusMetrics.spaceSM)
    }

    private func perBeatColumn(idx: Int) -> some View {
        let accSlot = store.accentSlot(forBeatIndex: idx)
        let acc = accSlot < store.accents.count ? store.accents[accSlot] : 1
        let subCount = beatSubdivisionCount(idx)
        let mask = beatSubMaskValue(idx)
        let fillCol: Color = acc == 0 ? Color.clear
            : (idx == 0 && acc == 2 ? TonusStudioColor.rootRingAmber
               : (acc >= 2 ? store.palette.accent : Color.primary.opacity(TonusMetrics.opacitySoft)))
        let textCol: Color = acc == 0 ? .secondary
            : (idx == 0 && acc == 2 ? TonusStudioColor.pegSoundingText
               : (acc >= 2 ? store.palette.accentContrast : .primary))
        let dash = StrokeStyle(
            lineWidth: TonusMetrics.strokeThin,
            dash: [TonusMetrics.metroRadialDashOn * 0.5, TonusMetrics.metroRadialDashOff * 0.5]
        )
        return VStack(spacing: TonusMetrics.spaceXS) {
            Button {
                store.cycleAccent(atBeatIndex: idx)
            } label: {
                Circle()
                    .fill(fillCol)
                    .overlay(
                        Circle()
                            .strokeBorder(
                                acc == 0 ? Color.secondary.opacity(TonusMetrics.opacityMedium) : .clear,
                                style: dash
                            )
                    )
                    .overlay(
                        Text(verbatim: "\(idx + 1)")
                            .font(.caption2.weight(.bold).monospacedDigit())
                            .foregroundStyle(textCol)
                    )
                    .frame(width: TonusMetrics.metroBeatAccentDotSize, height: TonusMetrics.metroBeatAccentDotSize)
            }
            .buttonStyle(.plain)
            .help(store.t("metronome", "beatWedgeHelp", fallback: "Click to cycle Accent / Normal / Mute"))

            Menu {
                ForEach(1...6, id: \.self) { s in
                    Button {
                        store.setBeatSubdivision(at: idx, value: UInt8(s))
                    } label: {
                        Text(verbatim: "\(s)")
                    }
                }
            } label: {
                Text(verbatim: "÷\(subCount)")
                    .font(.caption2.weight(.semibold).monospacedDigit())
                    .padding(.horizontal, TonusMetrics.spaceXS)
                    .padding(.vertical, TonusMetrics.spaceXXS)
                    .background(RoundedRectangle(cornerRadius: TonusMetrics.radiusXS, style: .continuous).fill(store.palette.wellTop))
            }
            .menuStyle(.borderlessButton)
            .fixedSize()
            .help(store.t("metronome", "subdivide", fallback: "Sub"))

            HStack(spacing: TonusMetrics.spaceXXS) {
                ForEach(0..<subCount, id: \.self) { slot in
                    subSlotButton(beatIndex: idx, slotIndex: slot, isOn: (mask & (1 << UInt8(slot))) != 0)
                }
            }
        }
        .frame(minWidth: TonusMetrics.metroBeatColMinWidth)
        .padding(.vertical, TonusMetrics.spaceXS)
        .padding(.horizontal, TonusMetrics.spaceXS)
        .background(
            RoundedRectangle(cornerRadius: TonusMetrics.radiusSM, style: .continuous)
                .fill(store.palette.wellTop.opacity(TonusMetrics.opacityStrong))
        )
    }

    private func subSlotButton(beatIndex: Int, slotIndex: Int, isOn: Bool) -> some View {
        let fillCol: Color = isOn ? (slotIndex == 0 ? store.palette.accent : store.palette.accentBright) : Color.clear
        let strokeCol: Color = isOn ? .clear : Color.secondary.opacity(TonusMetrics.opacityMedium)
        return Button {
            store.toggleBeatSubSlot(beatIndex: beatIndex, slotIndex: slotIndex)
        } label: {
            Circle()
                .fill(fillCol)
                .overlay(Circle().strokeBorder(strokeCol, lineWidth: TonusMetrics.hairline))
                .frame(width: TonusMetrics.metroSubToggleSize, height: TonusMetrics.metroSubToggleSize)
                .frame(minWidth: TonusMetrics.metroSubToggleHitSize, minHeight: TonusMetrics.metroSubToggleHitSize)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(String(format: store.t("metronome", "subSlotA11y", fallback: "Beat %d slot %d"), beatIndex + 1, slotIndex + 1))
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    @ViewBuilder
    private func controlRow<Control: View>(_ title: String, isCompact: Bool = false, @ViewBuilder control: () -> Control) -> some View {
        if isCompact || dynamicTypeSize.isAccessibilitySize {
            VStack(alignment: .leading, spacing: TonusMetrics.spaceXS) {
                Text(title)
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(.secondary)
                control()
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        } else {
            HStack(spacing: TonusMetrics.spaceMD) {
                Text(title)
                    .font(.subheadline.weight(.medium))
                    .foregroundStyle(.secondary)
                    .frame(width: TonusMetrics.metroControlsLabelWidth, alignment: .leading)
                control()
            }
        }
    }

    private var rampStepBpmStepper: some View {
        Stepper(value: Binding(
            get: { store.trainerStepBpm },
            set: { store.setTrainerStepBpm($0) }
        ), in: 0.5...20, step: 0.5) {
            Text(verbatim: "\(store.t("metronome", "stepLabel", fallback: "Step")) \(formattedStepBpm) BPM")
                .font(.subheadline.monospacedDigit())
                .lineLimit(1)
        }
        .accessibilityLabel(store.t("metronome", "bpmStepA11y", fallback: "BPM step increment"))
    }

    private var rampBarsPerStepStepper: some View {
        let unitWord = store.trainerBarsPerStep == 1
            ? store.t("metronome", "barSingular", fallback: "bar")
            : store.t("metronome", "barPlural", fallback: "bars")
        return Stepper(value: Binding(
            get: { Int(store.trainerBarsPerStep) },
            set: { store.setTrainerBarsPerStep($0) }
        ), in: 1...64, step: 1) {
            Text(verbatim: "\(store.t("metronome", "everyLabel", fallback: "Every")) \(store.trainerBarsPerStep) \(unitWord)")
                .font(.subheadline.monospacedDigit())
                .lineLimit(1)
        }
        .accessibilityLabel(store.t("metronome", "barsPerStepA11y", fallback: "Bars per step"))
    }
}
