import SwiftUI
import TonusCore

/// Right-Hand Pattern Drill: Stage header with Play + BPM + beat anticipation dots,
/// inline pattern switcher dropdown, compact mini chord diagram, step symbol legend,
/// and clean speed chips + fine ±5% stepper.
public struct PatternDrillView: View {
    let store: TonusStore
    @Environment(\.dynamicTypeSize) private var dynamicTypeSize
    @State private var showChordPicker = false

    public init(store: TonusStore) {
        self.store = store
    }

    private struct QuickChordItem: Identifiable {
        let rootPC: UInt8
        let quality: UInt8
        var id: String { "\(rootPC)-\(quality)" }
    }

    private let quickSpeeds = [50, 60, 70, 80, 90, 100]
    private let quickChords: [QuickChordItem] = [
        QuickChordItem(rootPC: 0, quality: 0),
        QuickChordItem(rootPC: 7, quality: 0),
        QuickChordItem(rootPC: 9, quality: 1),
        QuickChordItem(rootPC: 5, quality: 0),
        QuickChordItem(rootPC: 2, quality: 0),
        QuickChordItem(rootPC: 4, quality: 1),
    ]

    public var body: some View {
        let pattern = store.activeLibPattern
        let effectiveBpm = Int((store.trainerBpm * Double(store.trainerSpeedPct) / 100.0).rounded())
        let flats = store.useFlatsForDisplay
        let activeChordSymbol = store.practiceChordDisplayLabel(
            rootPC: store.chordRootPC,
            quality: store.chordQuality,
            bassPC: store.chordSlashBassPC,
            capoFret: store.capoFret,
            flats: flats
        )
        let activeVoicing = store.selectedLibraryVoicing
        let bestBpm = pattern.flatMap { store.trainerProgress.patternBestBpm[$0.id] }.map { Int($0.rounded()) } ?? 0
        let pulses = (0..<max(4, store.chordInstrument.openMidis.count)).map { store.trainerFrame.pulse(for: $0) }

        GeometryReader { geo in
            let canPinStage = pattern != nil
                && !dynamicTypeSize.isAccessibilitySize
                && dynamicTypeSize < .xxLarge
                && (pattern?.steps.count ?? 0) <= 8
                && geo.size.height >= TonusMetrics.practiceDemoPinMinHeight
                && geo.size.width >= TonusMetrics.practiceDemoInlineMinWidth

            if canPinStage, let pattern {
                VStack(spacing: TonusMetrics.spaceZero) {
                    HStack(spacing: TonusMetrics.spaceZero) {
                        stageCard(
                            pattern: pattern,
                            effectiveBpm: effectiveBpm,
                            flats: flats,
                            activeChordSymbol: activeChordSymbol,
                            activeVoicing: activeVoicing,
                            bestBpm: bestBpm,
                            pulses: pulses
                        )
                        Spacer(minLength: TonusMetrics.spaceZero)
                    }
                    .padding(.horizontal, TonusMetrics.spaceLG)
                    .padding(.vertical, TonusMetrics.spaceMD)
                    .background(store.palette.surfaceTint)

                    ScrollView {
                        controlsCard
                            .padding(TonusMetrics.spaceLG)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .tonusScrollEdgeEffect()
                }
                .frame(width: geo.size.width, height: geo.size.height, alignment: .top)
            } else {
                ScrollView {
                    VStack(alignment: .leading, spacing: TonusMetrics.spaceLG) {
                        if let pattern {
                            stageCard(
                                pattern: pattern,
                                effectiveBpm: effectiveBpm,
                                flats: flats,
                                activeChordSymbol: activeChordSymbol,
                                activeVoicing: activeVoicing,
                                bestBpm: bestBpm,
                                pulses: pulses
                            )
                        }
                        controlsCard
                    }
                    .padding(TonusMetrics.spaceLG)
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .tonusScrollEdgeEffect()
                .frame(width: geo.size.width, height: geo.size.height, alignment: .top)
            }
        }
    }

    private var instrumentPicker: some View {
        Picker("Instrument", selection: Binding(
            get: { store.chordInstrument },
            set: { store.selectChordInstrument($0) }
        )) {
            Text(store.t("instruments", "guitarShort", fallback: "Guitar")).tag(TonusChordInstrumentKind.guitarStandard)
            Text(store.t("instruments", "ukeHighG", fallback: "Uke Hi-G")).tag(TonusChordInstrumentKind.ukuleleHighG)
            Text(store.t("instruments", "ukeLowG", fallback: "Uke Lo-G")).tag(TonusChordInstrumentKind.ukuleleLowG)
        }
        .pickerStyle(.segmented)
        .labelsHidden()
    }

    private func stageCard(
        pattern: TonusPatternDef,
        effectiveBpm: Int,
        flats: Bool,
        activeChordSymbol: String,
        activeVoicing: TonusLibraryChordInfo?,
        bestBpm: Int,
        pulses: [Float]
    ) -> some View {
        let beatCount = max(1, Int(pattern.timeSigNum))
        let sub = max(1, Int(pattern.subdivision))
        let activeBeat = pattern.compound68
            ? (store.trainerFrame.activeStep / 3) % max(1, beatCount / 3)
            : (store.trainerFrame.activeStep / sub) % beatCount
        let displayDotCount = pattern.compound68 ? max(2, beatCount / 3) : min(4, beatCount)

        return TonusCard(palette: store.palette) {
            VStack(alignment: .leading, spacing: TonusMetrics.spaceMD) {
                // Stage header: Play + BPM + Instrument + beat anticipation dots
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: TonusMetrics.spaceMD) {
                        stageTransportControls(effectiveBpm: effectiveBpm)
                        Spacer(minLength: TonusMetrics.spaceSM)
                        instrumentPicker
                            .fixedSize(horizontal: true, vertical: false)
                        beatAnticipationDots(count: displayDotCount, activeBeat: activeBeat % displayDotCount)
                    }
                    VStack(alignment: .leading, spacing: TonusMetrics.spaceSM) {
                        HStack(spacing: TonusMetrics.spaceMD) {
                            stageTransportControls(effectiveBpm: effectiveBpm)
                            Spacer(minLength: TonusMetrics.spaceSM)
                            beatAnticipationDots(count: displayDotCount, activeBeat: activeBeat % displayDotCount)
                        }
                        instrumentPicker
                            .fixedSize(horizontal: true, vertical: false)
                    }
                }

                // Pattern title + inline switcher dropdown + mini chord diagram
                let infoBlock = VStack(alignment: .leading, spacing: TonusMetrics.spaceSM) {
                    TonusFlowLayout(spacing: TonusMetrics.spaceSM, lineSpacing: TonusMetrics.spaceXS, alignment: .leading) {
                        Text(store.patternDisplayTitle(pattern))
                            .font(.title2.weight(.bold))
                            .lineLimit(2)

                        Menu {
                            let strumPats = store.libPatterns.filter { $0.category == 0 }
                            let pickPats = store.libPatterns.filter { $0.category == 1 }
                            if !strumPats.isEmpty {
                                Section(store.t("rhythms", "strum", fallback: "Strum")) {
                                    ForEach(strumPats) { p in
                                        Button {
                                            store.selectPattern(p)
                                        } label: {
                                            if Int(p.index) == store.selectedPatternIndex {
                                                Label(store.patternDisplayTitle(p), systemImage: "checkmark")
                                            } else {
                                                Text(store.patternDisplayTitle(p))
                                            }
                                        }
                                    }
                                }
                            }
                            if !pickPats.isEmpty {
                                Section(store.t("rhythms", "pick", fallback: "Pick")) {
                                    ForEach(pickPats) { p in
                                        Button {
                                            store.selectPattern(p)
                                        } label: {
                                            if Int(p.index) == store.selectedPatternIndex {
                                                Label(store.patternDisplayTitle(p), systemImage: "checkmark")
                                            } else {
                                                Text(store.patternDisplayTitle(p))
                                            }
                                        }
                                    }
                                }
                            }
                        } label: {
                            Image(systemName: "music.note.list")
                                .frame(minWidth: TonusMetrics.controlHeightMac - TonusMetrics.spaceXS, minHeight: TonusMetrics.controlHeightMac - TonusMetrics.spaceXS)
                                .contentShape(Rectangle())
                        }
                        .menuStyle(.borderlessButton)
                        .fixedSize(horizontal: true, vertical: false)
                        .help(store.t("practice", "switchPattern", fallback: "Switch Pattern"))
                        .accessibilityLabel(store.t("practice", "switchPattern", fallback: "Switch Pattern"))

                        if bestBpm > 0 {
                            Text(verbatim: "\(store.t("practice", "bestBpm", fallback: "Best")) \(bestBpm) BPM")
                                .font(.caption2.weight(.semibold).monospacedDigit())
                                .padding(.horizontal, TonusMetrics.spaceSM)
                                .padding(.vertical, TonusMetrics.spaceXXS)
                                .background(Capsule().fill(Color.primary.opacity(TonusMetrics.opacitySubtle * 0.5)))
                                .foregroundStyle(.secondary)
                        }
                    }

                    Text(verbatim: "\(pattern.timeSigNum)/\(pattern.timeSigDen) · \(effectiveBpm) BPM (\(store.trainerSpeedPct)%) · \(store.genreTitle(pattern.genre))")
                        .font(.subheadline.monospacedDigit())
                        .foregroundStyle(.secondary)

                    // Active chord chip + adaptive wrapping quick chord chips (zero horizontal peeks)
                    TonusFlowLayout(spacing: TonusMetrics.spaceXS, lineSpacing: TonusMetrics.spaceXS, alignment: .leading) {
                        Button {
                            showChordPicker = true
                        } label: {
                            Label(activeChordSymbol, systemImage: "music.note")
                                .font(.caption.weight(.bold))
                                .padding(.horizontal, TonusMetrics.spaceSM)
                                .padding(.vertical, TonusMetrics.spaceXS)
                                .background(Capsule().fill(store.palette.accentSoft))
                                .foregroundStyle(store.palette.accentBright)
                        }
                        .buttonStyle(.plain)
                        .help(store.t("practice", "changeChordHelp", fallback: "Change practice chord"))
                        .accessibilityLabel(String(format: store.t("practice", "activeChordA11y", fallback: "Active chord: %@. Click to change."), activeChordSymbol))
                        .popover(isPresented: $showChordPicker) {
                            #if os(macOS)
                            ChordSlotPickerPopover(
                                title: store.t("practice", "practiceChordTitle", fallback: "Practice Chord"),
                                rootPC: store.chordRootPC,
                                quality: store.chordQuality,
                                flats: flats,
                                palette: store.palette,
                                rootLabel: store.t("practice", "rootLabel", fallback: "Root"),
                                qualityLabel: store.t("practice", "qualityLabel", fallback: "Quality"),
                                removeLabel: store.t("practice", "removeLabel", fallback: "Remove"),
                                doneLabel: store.t("practice", "doneLabel", fallback: "Done"),
                                qualityTitleProvider: { store.chordQualityTitle(UInt8($0)) },
                                onSelect: { r, q in
                                    store.selectLibraryChord(rootPC: r, quality: q, bassPC: -1)
                                    if store.trainerPlaying { store.pushTrainerConfig() }
                                },
                                onClose: {
                                    showChordPicker = false
                                }
                            )
                            .frame(width: TonusMetrics.chordEditorPopoverWidth, height: TonusMetrics.chordEditorPopoverHeight)
                            #else
                            ScrollView {
                                ChordSlotPickerPopover(
                                    title: store.t("practice", "practiceChordTitle", fallback: "Practice Chord"),
                                    rootPC: store.chordRootPC,
                                    quality: store.chordQuality,
                                    flats: flats,
                                    palette: store.palette,
                                    rootLabel: store.t("practice", "rootLabel", fallback: "Root"),
                                    qualityLabel: store.t("practice", "qualityLabel", fallback: "Quality"),
                                    removeLabel: store.t("practice", "removeLabel", fallback: "Remove"),
                                    doneLabel: store.t("practice", "doneLabel", fallback: "Done"),
                                    qualityTitleProvider: { store.chordQualityTitle(UInt8($0)) },
                                    onSelect: { r, q in
                                        store.selectLibraryChord(rootPC: r, quality: q, bassPC: -1)
                                        if store.trainerPlaying { store.pushTrainerConfig() }
                                    },
                                    onClose: {
                                        showChordPicker = false
                                    }
                                )
                            }
                            .frame(maxWidth: .infinity, minHeight: TonusMetrics.chordEditorPopoverHeight)
                            #endif
                        }

                        ForEach(quickChords) { pair in
                            let active = store.chordRootPC == pair.rootPC && store.chordQuality == pair.quality && store.chordSlashBassPC < 0
                            let sym = TonusChordText.chordSymbol(rootPC: pair.rootPC, quality: pair.quality, flats: flats)
                            Button {
                                store.selectLibraryChord(rootPC: pair.rootPC, quality: pair.quality, bassPC: -1)
                                if store.trainerPlaying { store.pushTrainerConfig() }
                            } label: {
                                Text(sym)
                                    .font(.caption.weight(active ? .bold : .medium))
                                    .padding(.horizontal, TonusMetrics.spaceSM)
                                    .frame(minHeight: TonusMetrics.controlHeightMac - TonusMetrics.spaceXS)
                                    .background(RoundedRectangle(cornerRadius: TonusMetrics.radiusXS, style: .continuous).fill(active ? store.palette.accent : Color.primary.opacity(TonusMetrics.opacitySubtle * 0.45)))
                                    .foregroundStyle(active ? store.palette.accentContrast : .primary)
                            }
                            .buttonStyle(.plain)
                            .accessibilityAddTraits(active ? .isSelected : [])
                        }
                        Button(store.t("practice", "moreLabel", fallback: "More…")) {
                            showChordPicker = true
                        }
                        .buttonStyle(.plain)
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(store.palette.accentBright)
                        .padding(.horizontal, TonusMetrics.spaceXS)
                        .frame(minHeight: TonusMetrics.controlHeightMac - TonusMetrics.spaceXS)
                        .help(store.t("practice", "moreChordsHelp", fallback: "Pick any chord root and quality"))
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }

                let diagramCard: AnyView? = activeVoicing.map { voicing in
                    AnyView(
                        VStack(spacing: TonusMetrics.spaceXXS) {
                            FretboardDiagramView(
                                voicing: voicing,
                                palette: store.palette,
                                displayMode: store.chordDisplayMode,
                                leftHanded: store.leftHanded,
                                capoFret: Int(store.capoFret),
                                mini: true,
                                stringPulses: pulses,
                                pluckLabelFormat: store.t("chords", "pluckStringA11y", fallback: "Pluck string %d"),
                                onPluckString: { idx in
                                    store.pluckDiagramString(
                                        voicing: voicing,
                                        stringIndex: idx,
                                        capoOffset: Int32(store.capoFret),
                                        openMidisOverride: store.selectedPracticeCapoOpenMidis
                                    )
                                }
                            )
                        }
                        .padding(TonusMetrics.spaceSM)
                        .background(
                            RoundedRectangle(cornerRadius: TonusMetrics.radiusMD, style: .continuous)
                                .fill(store.palette.wellTop)
                        )
                        .overlay(
                            RoundedRectangle(cornerRadius: TonusMetrics.radiusMD, style: .continuous)
                                .strokeBorder(store.palette.borderSubtle, lineWidth: TonusMetrics.hairline)
                        )
                    )
                }

                ViewThatFits(in: .horizontal) {
                    HStack(alignment: .top, spacing: TonusMetrics.spaceLG) {
                        infoBlock
                            .frame(minWidth: TonusMetrics.sidebarIdealWidth * 1.4, maxWidth: .infinity, alignment: .leading)
                        if let diagramCard { diagramCard }
                    }
                    VStack(alignment: .leading, spacing: TonusMetrics.spaceMD) {
                        infoBlock
                        if let diagramCard {
                            HStack {
                                Spacer(minLength: TonusMetrics.spaceZero)
                                diagramCard
                                Spacer(minLength: TonusMetrics.spaceZero)
                            }
                        }
                    }
                }

                PracticeMixBar(store: store)

                RightHandTimelineView(
                    pattern: pattern,
                    activeStep: store.trainerPlaying ? store.trainerFrame.activeStep : -1,
                    isUkulele: store.chordInstrument.isUkulele,
                    palette: store.palette,
                    focusMode: true,
                    showLegend: true,
                    roleLabels: RightHandTimelineView.TimelineRoleLabels(
                        accent: store.t("practice", "timelineAccent", fallback: "Accent"),
                        bass: store.t("practice", "timelineBass", fallback: "Bass"),
                        treble: store.t("practice", "timelineTreble", fallback: "Treble"),
                        pinch: store.t("practice", "timelinePinch", fallback: "Pinch"),
                        pluck: store.t("practice", "timelinePluck", fallback: "Pluck"),
                        hold: store.t("practice", "timelineRest", fallback: "Rest"),
                        mute: store.t("practice", "timelineMute", fallback: "Mute"),
                        roll: store.t("practice", "timelineArp", fallback: "Tie"),
                        down: store.t("rhythms", "down", fallback: "Down"),
                        up: store.t("rhythms", "up", fallback: "Up"),
                        swingBadgeFormat: store.t("practice", "swingBadge", fallback: "Swing %d%%")
                    )
                )
            }
            .padding(TonusMetrics.spaceLG)
        }
    }

    private var controlsCard: some View {
        // Clean speed chips + fine ±5% stepper (no redundant slider collision)
        TonusCard(palette: store.palette) {
            VStack(alignment: .leading, spacing: TonusMetrics.spaceMD) {
                HStack(spacing: TonusMetrics.spaceMD) {
                    Text(store.t("practice", "speed", fallback: "Speed"))
                        .font(.headline)
                    Spacer()
                    Stepper(value: Binding(
                        get: { store.trainerSpeedPct },
                        set: { v in
                            store.trainerSpeedPct = max(50, min(100, v))
                            if store.trainerPlaying { store.pushTrainerConfig() }
                        }
                    ), in: 50...100, step: 5) {
                        Text(verbatim: "\(store.trainerSpeedPct)%")
                            .font(.headline.monospacedDigit())
                            .foregroundStyle(store.palette.accentBright)
                    }
                    .fixedSize(horizontal: true, vertical: false)
                }

                ViewThatFits(in: .horizontal) {
                    HStack(spacing: TonusMetrics.spaceSM) {
                        ForEach(quickSpeeds, id: \.self) { pct in
                            speedChip(pct)
                                .frame(minWidth: TonusMetrics.metroPolyChipMinWidth)
                        }
                    }
                    LazyVGrid(
                        columns: Array(repeating: GridItem(.flexible(), spacing: TonusMetrics.spaceSM), count: 3),
                        spacing: TonusMetrics.spaceSM
                    ) {
                        ForEach(quickSpeeds, id: \.self) { pct in
                            speedChip(pct)
                        }
                    }
                }

                Toggle(store.t("practice", "singleBarLoop", fallback: "1-Bar Loop"), isOn: Binding(
                    get: { store.trainerSingleBarLoop },
                    set: { v in
                        store.trainerSingleBarLoop = v
                        if store.trainerPlaying { store.pushTrainerConfig() }
                    }
                ))
                .tonusSwitchToggle(tint: store.uiTint)
            }
            .padding(TonusMetrics.spaceLG)
        }
    }

    private func speedChip(_ pct: Int) -> some View {
        let active = store.trainerSpeedPct == pct
        return Button {
            store.trainerSpeedPct = pct
            if store.trainerPlaying { store.pushTrainerConfig() }
        } label: {
            Text(verbatim: "\(pct)%")
                .font(.caption.weight(active ? .bold : .medium).monospacedDigit())
                .lineLimit(1)
                .frame(maxWidth: .infinity, minHeight: TonusMetrics.controlHeightMac - TonusMetrics.spaceXS)
                .padding(.vertical, TonusMetrics.spaceXXS)
                .background(RoundedRectangle(cornerRadius: TonusMetrics.radiusXS, style: .continuous).fill(active ? store.palette.accent : Color.primary.opacity(TonusMetrics.opacitySubtle * 0.5)))
                .foregroundStyle(active ? store.palette.accentContrast : .primary)
        }
        .buttonStyle(.plain)
    }

    private func stageTransportControls(effectiveBpm: Int) -> some View {
        let playBtn = Button {
            store.toggleTrainerPlayback()
        } label: {
            Label(
                store.trainerPlaying ? store.t("practice", "stop", fallback: "Stop") : store.t("practice", "play", fallback: "Play"),
                systemImage: store.trainerPlaying ? "stop.fill" : "play.fill"
            )
            .foregroundStyle(store.trainerPlaying ? store.palette.onFlatIndicator : store.palette.accentContrast)
            .lineLimit(1)
        }
        .tonusSolidProminentButtonStyle(
            fill: store.trainerPlaying ? store.palette.flatIndicator : (store.usesSystemAccent ? Color.accentColor : store.palette.accent),
            foreground: store.trainerPlaying ? store.palette.onFlatIndicator : store.palette.accentContrast
        )
        .help(store.t("practice", "playStopHelp", fallback: "Play or stop practice loop (Space)"))

        let bpmCtrl = Stepper(value: Binding(
            get: { Int(store.trainerBpm.rounded()) },
            set: { v in
                store.trainerBpm = Double(v)
                if store.trainerPlaying { store.pushTrainerConfig() }
            }
        ), in: 40...220) {
            Text(verbatim: "\(Int(store.trainerBpm.rounded())) BPM")
                .font(.subheadline.weight(.semibold).monospacedDigit())
                .lineLimit(1)
                .frame(minWidth: TonusMetrics.bpmReadoutMinWidth, alignment: .leading)
        }
        .fixedSize(horizontal: true, vertical: false)

        return ViewThatFits(in: .horizontal) {
            HStack(spacing: TonusMetrics.spaceMD) {
                playBtn
                bpmCtrl
                if store.trainerSpeedPct < 100 {
                    Text(verbatim: "→ \(effectiveBpm) BPM")
                        .font(.caption.weight(.semibold).monospacedDigit())
                        .foregroundStyle(store.palette.accentBright)
                        .lineLimit(1)
                }
            }
            VStack(alignment: .leading, spacing: TonusMetrics.spaceSM) {
                playBtn
                HStack(spacing: TonusMetrics.spaceSM) {
                    bpmCtrl
                    if store.trainerSpeedPct < 100 {
                        Text(verbatim: "→ \(effectiveBpm) BPM")
                            .font(.caption.weight(.semibold).monospacedDigit())
                            .foregroundStyle(store.palette.accentBright)
                            .lineLimit(1)
                    }
                }
            }
        }
    }

    private func beatAnticipationDots(count: Int, activeBeat: Int) -> some View {
        HStack(spacing: TonusMetrics.spaceXS) {
            ForEach(0..<count, id: \.self) { idx in
                let lit = store.trainerPlaying && idx == activeBeat
                ZStack {
                    Circle()
                        .fill(lit ? store.palette.accentBright : Color.primary.opacity(TonusMetrics.opacitySubtle * 0.45))
                    Circle()
                        .strokeBorder(lit ? store.palette.accentBright : store.palette.borderStrong, lineWidth: lit ? TonusMetrics.strokeThin : TonusMetrics.hairline)
                    Text(verbatim: "\(idx + 1)")
                        .font(.caption2.weight(.bold).monospacedDigit())
                        .foregroundStyle(lit ? store.palette.accentContrast : .secondary)
                }
                .frame(width: TonusMetrics.drillSmallBeatDotSize, height: TonusMetrics.drillSmallBeatDotSize)
            }
        }
        .accessibilityLabel(store.t("metronome", "beatLabel", fallback: "Beat"))
    }
}
