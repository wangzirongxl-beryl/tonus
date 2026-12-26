import SwiftUI
import TonusCore

/// Reusable 4- or 6-string fretboard chord diagram with finger numbers, interval badges,
/// root rings, contiguous barre capsules, capo line, left-handed mirroring, live glowing
/// string vibration pulses, and tap-any-string-to-pluck interaction.
public struct FretboardDiagramView: View {
    let voicing: TonusLibraryChordInfo
    let palette: TonusPalette
    var displayMode: ChordDiagramDisplayMode = .fingers
    var leftHanded: Bool = false
    var capoFret: Int = 0
    var compact: Bool = false
    var mini: Bool = false
    var stringPulses: [Float] = []
    var pluckLabelFormat: String = "Pluck string %d"
    var onPluckString: ((Int) -> Void)?

    public init(
        voicing: TonusLibraryChordInfo,
        palette: TonusPalette,
        displayMode: ChordDiagramDisplayMode = .fingers,
        leftHanded: Bool = false,
        capoFret: Int = 0,
        compact: Bool = false,
        mini: Bool = false,
        stringPulses: [Float] = [],
        pluckLabelFormat: String = "Pluck string %d",
        onPluckString: ((Int) -> Void)? = nil
    ) {
        self.voicing = voicing
        self.palette = palette
        self.displayMode = displayMode
        self.leftHanded = leftHanded
        self.capoFret = capoFret
        self.compact = compact
        self.mini = mini
        self.stringPulses = stringPulses
        self.pluckLabelFormat = pluckLabelFormat
        self.onPluckString = onPluckString
    }

    private var diagramWidth: CGFloat {
        if mini { return TonusMetrics.chordMiniDiagramWidth }
        if compact { return TonusMetrics.chordDiagramWidth }
        return TonusMetrics.chordHeroDiagramWidth
    }

    private var diagramHeight: CGFloat {
        if mini { return TonusMetrics.chordMiniDiagramHeight }
        if compact { return TonusMetrics.chordDiagramHeight }
        return TonusMetrics.chordHeroDiagramHeight
    }

    private var dotDiameter: CGFloat {
        if mini { return TonusMetrics.iconSmall }
        if compact { return TonusMetrics.chordDotSize }
        return TonusMetrics.chordHeroDotSize
    }

    private var barreThickness: CGFloat {
        if mini { return TonusMetrics.spaceMD }
        if compact { return TonusMetrics.chordBarreHeight }
        return TonusMetrics.chordHeroBarreHeight
    }

    private func fingerColor(_ finger: UInt8, isRoot: Bool) -> Color {
        if isRoot && displayMode == .intervals {
            return TonusStudioColor.rootRingAmber
        }
        return TonusStudioColor.fingerColor(finger) ?? palette.accentBright
    }

    private func visualColumn(for stringIndex: Int, count: Int) -> Int {
        leftHanded ? (count - 1 - stringIndex) : stringIndex
    }

    private func pulse(for stringIndex: Int) -> Float {
        guard stringIndex >= 0 && stringIndex < stringPulses.count else { return 0 }
        return max(0, min(1, stringPulses[stringIndex]))
    }

    public var body: some View {
        let sCount = max(4, voicing.numStrings)
        let effectiveBase = max(1, Int(voicing.baseFret))
        let showNut = capoFret == 0 && effectiveBase <= 1
        let showCapoClamp = capoFret > 0 && effectiveBase <= 1
        let showElevatedCapoIndicator = capoFret > 0 && effectiveBase > 1
        let leftPad: CGFloat = mini
            ? TonusMetrics.chordDiagramLeftPadMini
            : (compact ? TonusMetrics.chordDiagramLeftPadCompact : TonusMetrics.chordDiagramLeftPadHero)
        let rightPad: CGFloat = mini
            ? TonusMetrics.chordDiagramRightPadMini
            : (compact ? TonusMetrics.chordDiagramRightPadCompact : TonusMetrics.chordDiagramRightPadHero)

        ZStack {
            Canvas { ctx, size in
                let topPad: CGFloat = mini ? TonusMetrics.spaceLG : (compact ? TonusMetrics.spaceXL : TonusMetrics.spaceXXL)
                let bottomPad: CGFloat = mini ? TonusMetrics.spaceXS : (displayMode == .fingers ? TonusMetrics.spaceMD : TonusMetrics.spaceLG + TonusMetrics.spaceXXS)
                let gridW = max(TonusMetrics.spaceXL, size.width - leftPad - rightPad)
                let gridH = max(TonusMetrics.spaceXL, size.height - topPad - bottomPad)
                let stringDx = gridW / CGFloat(max(1, sCount - 1))
                let fretDy = gridH / CGFloat(TonusMetrics.chordFretCount)

                // Nut or base fret line
                var nut = Path()
                nut.move(to: CGPoint(x: leftPad, y: topPad))
                nut.addLine(to: CGPoint(x: leftPad + gridW, y: topPad))
                ctx.stroke(
                    nut,
                    with: .color(.primary),
                    lineWidth: showNut ? TonusMetrics.chordNutThickness : TonusMetrics.strokeThin
                )

                if !showNut && !showCapoClamp {
                    // Reserve full dot radius + root ring overhang + explicit gap so string-0 dots/barres never cover fret labels (e.g. "8fr", "10fr", "12fr").
                    let dotLeftExtent = dotDiameter * 0.5 + TonusMetrics.spaceXS * 0.5
                    let labelGap: CGFloat = mini ? TonusMetrics.spaceXS : TonusMetrics.chordFretLabelGap
                    let labelRightX = leftPad - dotLeftExtent - labelGap
                    let fretFontSize: CGFloat = mini
                        ? TonusMetrics.microFontSize - TonusMetrics.hairline
                        : (compact ? TonusMetrics.microFontSize : TonusMetrics.badgeFontSize)
                    ctx.draw(
                        Text(verbatim: "\(effectiveBase)fr")
                            .font(.system(size: fretFontSize, weight: .semibold).monospacedDigit())
                            .foregroundStyle(.secondary),
                        at: CGPoint(x: labelRightX, y: topPad + fretDy * 0.5),
                        anchor: .trailing
                    )
                }

                // Fret wires
                for f in 1...TonusMetrics.chordFretCount {
                    let y = topPad + CGFloat(f) * fretDy
                    var wire = Path()
                    wire.move(to: CGPoint(x: leftPad, y: y))
                    wire.addLine(to: CGPoint(x: leftPad + gridW, y: y))
                    ctx.stroke(
                        wire,
                        with: .color(.secondary.opacity(TonusMetrics.opacityMedium)),
                        lineWidth: TonusMetrics.hairline
                    )
                }

                // Strings with live pulse glow
                for s in 0..<sCount {
                    let col = visualColumn(for: s, count: sCount)
                    let x = leftPad + CGFloat(col) * stringDx
                    let p = pulse(for: s)
                    let gaugeBase: CGFloat = sCount >= 6
                        ? TonusMetrics.strokeMed - CGFloat(s) * 0.22
                        : TonusMetrics.strokeThin - CGFloat(s) * 0.14
                    var line = Path()
                    line.move(to: CGPoint(x: x, y: topPad))
                    line.addLine(to: CGPoint(x: x, y: topPad + gridH))

                    if p > 0.04 {
                        var glowCtx = ctx
                        glowCtx.addFilter(.blur(radius: TonusMetrics.pulseGlowBlur * CGFloat(p)))
                        glowCtx.stroke(
                            line,
                            with: .color(TonusStudioColor.pulseGlow.opacity(Double(p))),
                            lineWidth: TonusMetrics.pulseLineMaxWidth * CGFloat(p) + TonusMetrics.hairline
                        )
                        ctx.stroke(
                            line,
                            with: .color(palette.accentBright.opacity(0.65 + 0.35 * Double(p))),
                            lineWidth: max(TonusMetrics.strokeMed, gaugeBase + CGFloat(p) * TonusMetrics.strokeThin)
                        )
                    } else {
                        ctx.stroke(
                            line,
                            with: .color(.secondary.opacity(TonusMetrics.opacityStrong)),
                            lineWidth: max(TonusMetrics.hairline, gaugeBase)
                        )
                    }
                }

                // Capo clamp bar sits cleanly on the top nut wire (or thin amber marker for higher-position shapes).
                if showCapoClamp {
                    let cy = topPad - TonusMetrics.capoClampHeight * 0.5
                    let rect = CGRect(x: leftPad - TonusMetrics.spaceXS, y: cy, width: gridW + TonusMetrics.spaceSM, height: TonusMetrics.capoClampHeight)
                    ctx.fill(Path(roundedRect: rect, cornerRadius: TonusMetrics.radiusPill), with: .color(TonusStudioColor.rootRingAmber.opacity(TonusMetrics.opacityStrong)))
                } else if showElevatedCapoIndicator {
                    let indicatorH = TonusMetrics.strokeMed
                    let cy = topPad - indicatorH - TonusMetrics.spaceXXS
                    let rect = CGRect(x: leftPad - TonusMetrics.spaceXXS, y: cy, width: gridW + TonusMetrics.spaceXS, height: indicatorH)
                    ctx.fill(Path(roundedRect: rect, cornerRadius: TonusMetrics.radiusPill), with: .color(TonusStudioColor.rootRingAmber.opacity(TonusMetrics.opacityStrong)))
                }

                // Contiguous barre capsule (mirrored cleanly in left-handed mode)
                if voicing.barreFret > 0 {
                    let cFrom = visualColumn(for: max(0, min(sCount - 1, voicing.barreFromString)), count: sCount)
                    let cTo = visualColumn(for: max(0, min(sCount - 1, voicing.barreToString)), count: sCount)
                    let colStart = min(cFrom, cTo)
                    let colEnd = max(cFrom, cTo)
                    let rel = max(1, min(TonusMetrics.chordFretCount, Int(voicing.barreFret) - effectiveBase + 1))
                    let by = topPad + (CGFloat(rel) - 0.5) * fretDy - barreThickness * 0.5
                    let bx = leftPad + CGFloat(colStart) * stringDx - dotDiameter * 0.42
                    let bw = CGFloat(colEnd - colStart) * stringDx + dotDiameter * 0.84
                    let rect = CGRect(x: bx, y: by, width: bw, height: barreThickness)
                    ctx.fill(
                        Path(roundedRect: rect, cornerRadius: TonusMetrics.radiusPill),
                        with: .color(palette.accent.opacity(TonusMetrics.opacityStrong))
                    )
                }

                // Muted / open / fretted markers
                for s in 0..<sCount {
                    let fret = s < voicing.frets.count ? voicing.frets[s] : -1
                    let finger = s < voicing.fingers.count ? voicing.fingers[s] : 0
                    let iv = s < voicing.intervals.count ? voicing.intervals[s] : .muted
                    let isRoot = (voicing.rootStringMask & (1 << s)) != 0
                    let col = visualColumn(for: s, count: sCount)
                    let x = leftPad + CGFloat(col) * stringDx
                    let p = pulse(for: s)
                    let markerY = topPad * 0.46

                    if fret < 0 {
                        ctx.draw(
                            Text(verbatim: "×")
                                .font(.system(size: mini ? TonusMetrics.microFontSize : TonusMetrics.badgeFontSize, weight: .bold))
                                .foregroundStyle(.secondary),
                            at: CGPoint(x: x, y: markerY)
                        )
                    } else if fret == 0 || (capoFret > 0 && Int(fret) == capoFret && finger == 0) {
                        let r = mini ? TonusMetrics.spaceXS : TonusMetrics.radiusXS
                        let circle = Path(ellipseIn: CGRect(x: x - r, y: markerY - r, width: r * 2, height: r * 2))
                        if p > 0.08 {
                            ctx.fill(circle, with: .color(TonusStudioColor.pulseGlow.opacity(Double(p) * TonusMetrics.opacityStrong)))
                        }
                        ctx.stroke(
                            circle,
                            with: .color(isRoot ? TonusStudioColor.rootRingAmber : palette.accentBright),
                            lineWidth: isRoot ? TonusMetrics.strokeMed : TonusMetrics.strokeThin
                        )
                        if !mini && displayMode != .fingers {
                            ctx.draw(
                                Text(iv.label)
                                    .font(.system(size: TonusMetrics.microFontSize - TonusMetrics.hairline, weight: .semibold))
                                    .foregroundStyle(isRoot ? TonusStudioColor.rootRingAmber : .secondary),
                                at: CGPoint(x: x, y: topPad + gridH + TonusMetrics.spaceSM)
                            )
                        }
                    } else {
                        let rel = Int(fret) - effectiveBase + 1
                        let clamped = max(1, min(TonusMetrics.chordFretCount, rel))
                        let y = topPad + (CGFloat(clamped) - 0.5) * fretDy
                        let scale = 1.0 + CGFloat(p) * 0.16
                        let d = dotDiameter * scale
                        let dotRect = CGRect(x: x - d * 0.5, y: y - d * 0.5, width: d, height: d)
                        let dotColor = p > 0.15 ? TonusStudioColor.pulseGlow : fingerColor(finger, isRoot: isRoot)
                        ctx.fill(Path(ellipseIn: dotRect), with: .color(dotColor))
                        if isRoot {
                            let ringD = d + TonusMetrics.spaceXS
                            let ringRect = CGRect(x: x - ringD * 0.5, y: y - ringD * 0.5, width: ringD, height: ringD)
                            ctx.stroke(Path(ellipseIn: ringRect), with: .color(TonusStudioColor.rootRingAmber), lineWidth: TonusMetrics.strokeMed)
                        }
                        if !mini {
                            let text: String
                            switch displayMode {
                            case .fingers: text = finger > 0 ? "\(finger)" : ""
                            case .intervals: text = iv.label
                            case .both: text = finger > 0 ? "\(finger)" : iv.label
                            }
                            if !text.isEmpty {
                                let darkInk = p > 0.15 || (displayMode == .intervals && isRoot)
                                ctx.draw(
                                    Text(verbatim: text)
                                        .font(.system(size: compact ? TonusMetrics.microFontSize - TonusMetrics.hairline : TonusMetrics.badgeFontSize, weight: .bold))
                                        .foregroundStyle(darkInk ? TonusStudioColor.pegSelectedText : TonusStudioColor.fingerTextColor(finger)),
                                    at: CGPoint(x: x, y: y)
                                )
                            }
                            if displayMode != .fingers && !iv.label.isEmpty {
                                ctx.draw(
                                    Text(iv.label)
                                        .font(.system(size: TonusMetrics.microFontSize - TonusMetrics.hairline, weight: .semibold))
                                        .foregroundStyle(isRoot ? TonusStudioColor.rootRingAmber : .secondary),
                                    at: CGPoint(x: x, y: topPad + gridH + TonusMetrics.spaceSM)
                                )
                            }
                        }
                    }
                }
            }
            .frame(width: diagramWidth, height: diagramHeight)

            // Interactive transparent pluck hit zones per string
            if let onPluckString, !mini {
                HStack(spacing: TonusMetrics.spaceZero) {
                    ForEach(0..<sCount, id: \.self) { visualCol in
                        let stringIdx = leftHanded ? (sCount - 1 - visualCol) : visualCol
                        Button {
                            onPluckString(stringIdx)
                        } label: {
                            Color.clear
                                .frame(maxWidth: .infinity, maxHeight: .infinity)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(String(format: pluckLabelFormat, sCount - stringIdx))
                    }
                }
                .padding(.leading, leftPad)
                .padding(.trailing, rightPad)
                .frame(width: diagramWidth, height: diagramHeight)
            }
        }
        .accessibilityElement(children: .contain)
    }
}
