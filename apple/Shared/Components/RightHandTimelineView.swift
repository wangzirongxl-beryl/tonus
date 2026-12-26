import SwiftUI
import TonusCore

/// Synchronized right-hand strumming & fingerpicking (`p/i/m/a` or `T/I/M/A`) timeline
/// driven directly by latency-compensated `TonusTrainerFrameSnapshot.activeStep`.
/// Automatically wraps 16-step patterns into 2 balanced rows on narrow detail panes and
/// auto-scrolls the active step into view whenever horizontal scrolling is used.
public struct RightHandTimelineView: View {
    let pattern: TonusPatternDef
    let activeStep: Int
    let isUkulele: Bool
    let palette: TonusPalette
    var focusMode: Bool = false
    var showLegend: Bool = false
    var roleLabels: TimelineRoleLabels = .english

    @State private var containerWidth: CGFloat = 0

    public struct TimelineRoleLabels: Sendable {
        public let accent: String
        public let bass: String
        public let treble: String
        public let pinch: String
        public let pluck: String
        public let hold: String
        public let mute: String
        public let roll: String
        public let down: String
        public let up: String
        public let swingBadgeFormat: String

        public static let english = TimelineRoleLabels(
            accent: "Accent",
            bass: "Bass",
            treble: "Treble",
            pinch: "Pinch",
            pluck: "Pluck",
            hold: "Rest",
            mute: "Mute",
            roll: "Tie",
            down: "Down",
            up: "Up",
            swingBadgeFormat: "Swing %d%%"
        )

        public init(
            accent: String,
            bass: String,
            treble: String,
            pinch: String,
            pluck: String,
            hold: String,
            mute: String,
            roll: String,
            down: String,
            up: String,
            swingBadgeFormat: String = "Swing %d%%"
        ) {
            self.accent = accent; self.bass = bass; self.treble = treble
            self.pinch = pinch; self.pluck = pluck; self.hold = hold
            self.mute = mute; self.roll = roll; self.down = down; self.up = up
            self.swingBadgeFormat = swingBadgeFormat
        }
    }

    public init(
        pattern: TonusPatternDef,
        activeStep: Int,
        isUkulele: Bool,
        palette: TonusPalette,
        focusMode: Bool = false,
        showLegend: Bool = false,
        roleLabels: TimelineRoleLabels = .english
    ) {
        self.pattern = pattern
        self.activeStep = activeStep
        self.isUkulele = isUkulele
        self.palette = palette
        self.focusMode = focusMode
        self.showLegend = showLegend
        self.roleLabels = roleLabels
    }

    private func beatLabel(index: Int) -> String {
        if pattern.compound68 {
            return "\(index + 1)"
        }
        let sub = Int(max(1, pattern.subdivision))
        let beat = (index / sub) + 1
        let rem = index % sub
        if sub == 2 {
            return rem == 0 ? "\(beat)" : "&"
        } else if sub == 3 {
            switch rem {
            case 0: return "\(beat)"
            case 1: return "&"
            default: return "a"
            }
        } else if sub == 4 {
            switch rem {
            case 0: return "\(beat)"
            case 1: return "e"
            case 2: return "&"
            default: return "a"
            }
        }
        return "\(beat)"
    }

    private func fingerTokens(mask: UInt8) -> [String] {
        var out: [String] = []
        if (mask & 0x01) != 0 { out.append(isUkulele ? "T" : "p") }
        if (mask & 0x02) != 0 { out.append(isUkulele ? "I" : "i") }
        if (mask & 0x04) != 0 { out.append(isUkulele ? "M" : "m") }
        if (mask & 0x08) != 0 { out.append(isUkulele ? "A" : "a") }
        return out
    }

    private func actionSymbol(_ action: UInt8) -> String {
        switch action {
        case 2: "arrow.down"
        case 3: "arrow.up"
        case 4: "xmark"
        case 1: "arrow.right"
        case 5: "hand.point.up.left.fill"
        default: "minus"
        }
    }

    private func targetBadge(_ target: UInt8) -> String {
        switch target {
        case 1: "B"
        case 2: "T"
        default: ""
        }
    }

    private var shouldWrapIntoTwoRows: Bool {
        pattern.steps.count >= TonusMetrics.timelineRowWrapThreshold
            && containerWidth > 0
            && containerWidth < TonusMetrics.timelineWrapMinDetailWidth
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: TonusMetrics.spaceSM) {
            if shouldWrapIntoTwoRows {
                let mid = (pattern.steps.count + 1) / 2
                VStack(alignment: .leading, spacing: TonusMetrics.spaceSM) {
                    stepRow(indices: Array(0..<mid), expandToFill: true)
                    stepRow(indices: Array(mid..<pattern.steps.count), expandToFill: true)
                }
            } else {
                ScrollViewReader { proxy in
                    ScrollView(.horizontal, showsIndicators: false) {
                        stepRow(indices: Array(0..<pattern.steps.count), expandToFill: false)
                    }
                    .tonusHorizontalScrollFade()
                    .onChange(of: activeStep) { _, newStep in
                        guard newStep >= 0 && newStep < pattern.steps.count else { return }
                        withAnimation(.easeOut(duration: 0.12)) {
                            proxy.scrollTo(newStep, anchor: .center)
                        }
                    }
                }
            }

            if pattern.category == 1 || pattern.steps.contains(where: { $0.action == 5 }) {
                fingerPillBar
            }

            if showLegend || pattern.swingBps > 5000 {
                legendBar
            }
        }
        .onGeometryChange(for: CGFloat.self) { proxy in
            proxy.size.width
        } action: { newWidth in
            containerWidth = newWidth
        }
    }

    private func stepRow(indices: [Int], expandToFill: Bool) -> some View {
        HStack(spacing: TonusMetrics.spaceSM) {
            ForEach(indices, id: \.self) { idx in
                let step = pattern.steps[idx]
                stepTile(idx: idx, step: step, expandToFill: expandToFill)
                    .id(idx)
            }
        }
    }

    private func stepTile(idx: Int, step: TonusPatternStepDef, expandToFill: Bool) -> some View {
        let isActive = activeStep == idx
        let isAccent = step.accent == 2 || step.accent == 3
        let fTokens = fingerTokens(mask: step.fingerMask)
        let subTag = targetBadge(step.targetMode)

        return VStack(spacing: TonusMetrics.spaceXS) {
            HStack(spacing: TonusMetrics.spaceXXS) {
                Text(verbatim: ">")
                    .font(.caption2.weight(.bold))
                    .hidden()
                    .accessibilityHidden(true)
                Text(beatLabel(index: idx))
                    .font(.caption2.weight(.semibold).monospacedDigit())
                    .foregroundStyle(isActive ? palette.accentBright : .secondary)
                Text(verbatim: ">")
                    .font(.caption2.weight(.bold))
                    .foregroundStyle(TonusStudioColor.rootRingAmber)
                    .opacity(isAccent ? 1 : 0)
                    .accessibilityHidden(true)
            }

            if step.action == 5 && !fTokens.isEmpty {
                Text(fTokens.joined(separator: "+"))
                    .font((focusMode ? Font.headline : Font.subheadline).weight(.bold))
                    .foregroundStyle(isActive ? palette.accentBright : .primary)
            } else {
                Image(systemName: actionSymbol(step.action))
                    .font((focusMode ? Font.title2 : Font.title3).weight(isAccent ? .bold : .regular))
                    .foregroundStyle(
                        isActive
                            ? palette.accentBright
                            : (step.action == 4 ? TonusStudioColor.meterClipRose : .primary)
                    )
            }

            Text(stepCaption(step: step, fingers: fTokens, subset: subTag, isAccent: isAccent))
                .font(.caption2.weight(.medium))
                .foregroundStyle(.secondary)
                .lineLimit(1)
        }
        .frame(
            minWidth: expandToFill ? nil : (focusMode ? TonusMetrics.rhythmSlotMinWidth + TonusMetrics.spaceLG : TonusMetrics.rhythmSlotMinWidth),
            maxWidth: expandToFill ? .infinity : nil
        )
        .frame(height: focusMode ? TonusMetrics.rhythmFocusHeight : TonusMetrics.rhythmSlotHeight)
        .padding(.horizontal, TonusMetrics.spaceXS)
        .background(
            RoundedRectangle(cornerRadius: TonusMetrics.radiusSM, style: .continuous)
                .fill(isActive ? palette.accent.opacity(TonusMetrics.opacitySoft) : Color.primary.opacity(TonusMetrics.opacitySubtle * 0.45))
        )
        .overlay(
            RoundedRectangle(cornerRadius: TonusMetrics.radiusSM, style: .continuous)
                .strokeBorder(isActive ? palette.accentBright : (isAccent ? palette.borderStrong : .clear), lineWidth: isActive ? TonusMetrics.strokeMed : TonusMetrics.hairline)
        )
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(stepAccessibilityLabel(index: idx, step: step, fingers: fTokens, isAccent: isAccent))
        .accessibilityAddTraits(isActive ? .isSelected : [])
    }

    private var legendBar: some View {
        TonusFlowLayout(
            spacing: TonusMetrics.spaceMD,
            lineSpacing: TonusMetrics.spaceXS,
            alignment: .leading
        ) {
            if showLegend {
                legendChip("D ↓", roleLabels.down)
                legendChip("U ↑", roleLabels.up)
                legendChip("·B", roleLabels.bass)
                legendChip("·T", roleLabels.treble)
                legendChip("~", roleLabels.roll)
                legendChip("–", roleLabels.hold)
                legendChip(">", roleLabels.accent, tint: TonusStudioColor.rootRingAmber)
                legendChip("X", roleLabels.mute, tint: TonusStudioColor.meterClipRose)
            }
            if pattern.swingBps > 5000 {
                let pct = Int((Double(pattern.swingBps) / 100.0).rounded())
                Text(verbatim: String(format: roleLabels.swingBadgeFormat, pct))
                    .font(.caption2.weight(.semibold).monospacedDigit())
                    .padding(.horizontal, TonusMetrics.spaceSM)
                    .padding(.vertical, TonusMetrics.spaceXXS)
                    .background(Capsule().fill(palette.accentSoft))
                    .foregroundStyle(palette.accentBright)
            }
        }
        .padding(.top, TonusMetrics.spaceXXS)
    }

    private func legendChip(_ symbol: String, _ meaning: String, tint: Color? = nil) -> some View {
        HStack(spacing: TonusMetrics.spaceXXS) {
            Text(verbatim: symbol)
                .font(.caption2.weight(.bold).monospaced())
                .foregroundStyle(tint ?? .primary)
            Text(meaning)
                .font(.caption2)
                .foregroundStyle(.secondary)
                .lineLimit(1)
        }
    }

    private func stepCaption(step: TonusPatternStepDef, fingers: [String], subset: String, isAccent: Bool) -> String {
        switch step.action {
        case 0: return roleLabels.hold
        case 1: return "~"
        case 2: return subset.isEmpty ? "D" : "D·\(subset)"
        case 3: return subset.isEmpty ? "U" : "U·\(subset)"
        case 4: return "X"
        case 5:
            if isAccent { return roleLabels.accent }
            if step.targetMode == 1 { return roleLabels.bass }
            if step.targetMode == 2 { return roleLabels.treble }
            if fingers.count >= 2 { return roleLabels.pinch }
            if (step.fingerMask & 0x01) != 0 { return roleLabels.bass }
            return roleLabels.pluck
        default: return ""
        }
    }

    private func stepAccessibilityLabel(index: Int, step: TonusPatternStepDef, fingers: [String], isAccent: Bool) -> String {
        let beat = beatLabel(index: index)
        let actionDesc: String = switch step.action {
        case 0: roleLabels.hold
        case 1: roleLabels.roll
        case 2: roleLabels.down
        case 3: roleLabels.up
        case 4: roleLabels.mute
        case 5:
            fingers.isEmpty ? roleLabels.pluck : "\(roleLabels.pluck) \(fingers.joined(separator: " "))"
        default: roleLabels.hold
        }
        return isAccent ? "\(beat), \(actionDesc), \(roleLabels.accent)" : "\(beat), \(actionDesc)"
    }

    private var fingerPillBar: some View {
        let activeMask: UInt8 = (activeStep >= 0 && activeStep < pattern.steps.count)
            ? pattern.steps[activeStep].fingerMask
            : 0
        let specs: [(UInt8, String, Color)] = [
            (0x01, isUkulele ? "T" : "p", TonusStudioColor.fingerIndex),
            (0x02, isUkulele ? "I" : "i", TonusStudioColor.fingerMiddle),
            (0x04, isUkulele ? "M" : "m", TonusStudioColor.fingerRing),
            (0x08, isUkulele ? "A" : "a", TonusStudioColor.fingerPinky),
        ]
        return TonusFlowLayout(
            spacing: TonusMetrics.spaceSM,
            lineSpacing: TonusMetrics.spaceXS,
            alignment: .leading
        ) {
            Text(isUkulele ? "T-I-M-A" : "p-i-m-a")
                .font(.caption2.weight(.semibold))
                .foregroundStyle(.secondary)
            ForEach(specs, id: \.0) { bit, label, color in
                let lit = (activeMask & bit) != 0
                Text(label)
                    .font(.caption.weight(.bold))
                    .frame(width: TonusMetrics.fingerPillSize, height: TonusMetrics.fingerPillSize)
                    .background(
                        Circle()
                            .fill(lit ? color : Color.primary.opacity(TonusMetrics.opacitySubtle * 0.5))
                    )
                    .foregroundStyle(lit ? palette.accentContrast : .secondary)
            }
        }
    }
}
