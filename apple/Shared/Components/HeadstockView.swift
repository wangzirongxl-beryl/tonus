import SwiftUI
import TonusCore

private struct PegPoint: Sendable {
    let postX: CGFloat // 0..100 % width — tuning post center on wood face
    let postY: CGFloat // 0..100 % height
    let knobX: CGFloat // 0..100 % width — center of floating note dial
    let knobY: CGFloat // 0..100 % height
}

private enum HeadstockPhotoKind: String, Sendable {
    case acoustic
    case classical
    case minimal
    case electric
    case bass
    case ukulele

    var imageName: String {
        "headstock_\(rawValue)"
    }

    var studioBg: Color {
        switch self {
        case .acoustic: TonusStudioColor.studioBgAcoustic
        case .classical: TonusStudioColor.studioBgClassical
        case .minimal: TonusStudioColor.studioBgMinimal
        case .electric: TonusStudioColor.studioBgElectric
        case .bass: TonusStudioColor.studioBgBass
        case .ukulele: TonusStudioColor.studioBgUkulele
        }
    }

    var isInline6: Bool { self == .electric }
    var isInline4: Bool { self == .bass }

    var dialDiameter: CGFloat {
        switch self {
        case .electric: 34
        case .bass: 42
        default: 40
        }
    }

    /// Exact percentages ported from `archive/spike-pwa:src/components/Headstock.tsx`.
    var leftPoints: [PegPoint] {
        switch self {
        case .acoustic:
            [
                PegPoint(postX: 37.8, postY: 25.0, knobX: 20.5, knobY: 25.0),
                PegPoint(postX: 39.0, postY: 43.3, knobX: 21.5, knobY: 43.3),
                PegPoint(postX: 39.2, postY: 61.5, knobX: 22.5, knobY: 61.5),
            ]
        case .classical:
            [
                PegPoint(postX: 40.5, postY: 33.8, knobX: 19.5, knobY: 33.8),
                PegPoint(postX: 40.5, postY: 48.2, knobX: 19.9, knobY: 48.2),
                PegPoint(postX: 41.2, postY: 62.8, knobX: 20.5, knobY: 62.8),
            ]
        case .minimal:
            [
                PegPoint(postX: 38.0, postY: 27.0, knobX: 20.0, knobY: 27.0),
                PegPoint(postX: 38.4, postY: 43.6, knobX: 20.6, knobY: 43.6),
                PegPoint(postX: 38.0, postY: 60.3, knobX: 20.0, knobY: 60.3),
            ]
        case .electric:
            [
                PegPoint(postX: 56.5, postY: 15.2, knobX: 40.0, knobY: 15.2),
                PegPoint(postX: 53.0, postY: 25.0, knobX: 35.6, knobY: 25.0),
                PegPoint(postX: 49.2, postY: 35.2, knobX: 32.0, knobY: 35.2),
                PegPoint(postX: 45.2, postY: 45.4, knobX: 28.5, knobY: 45.4),
                PegPoint(postX: 41.2, postY: 55.5, knobX: 25.0, knobY: 55.5),
                PegPoint(postX: 37.2, postY: 65.5, knobX: 21.4, knobY: 65.5),
            ]
        case .bass:
            [
                PegPoint(postX: 54.4, postY: 20.6, knobX: 31.9, knobY: 20.6),
                PegPoint(postX: 49.4, postY: 36.2, knobX: 27.2, knobY: 36.2),
                PegPoint(postX: 44.5, postY: 51.8, knobX: 22.6, knobY: 51.8),
                PegPoint(postX: 39.5, postY: 67.5, knobX: 17.4, knobY: 67.5),
            ]
        case .ukulele:
            [
                PegPoint(postX: 37.2, postY: 28.5, knobX: 17.8, knobY: 28.5),
                PegPoint(postX: 38.2, postY: 57.0, knobX: 18.8, knobY: 57.0),
            ]
        }
    }

    var rightPoints: [PegPoint] {
        switch self {
        case .acoustic:
            [
                PegPoint(postX: 63.5, postY: 25.0, knobX: 81.5, knobY: 25.0),
                PegPoint(postX: 62.4, postY: 43.3, knobX: 80.5, knobY: 43.3),
                PegPoint(postX: 62.2, postY: 61.5, knobX: 79.5, knobY: 61.5),
            ]
        case .classical:
            [
                PegPoint(postX: 60.5, postY: 33.8, knobX: 82.6, knobY: 33.8),
                PegPoint(postX: 60.5, postY: 48.2, knobX: 81.9, knobY: 48.2),
                PegPoint(postX: 60.2, postY: 62.8, knobX: 81.2, knobY: 62.8),
            ]
        case .minimal:
            [
                PegPoint(postX: 63.0, postY: 27.0, knobX: 80.9, knobY: 27.0),
                PegPoint(postX: 62.4, postY: 43.6, knobX: 80.4, knobY: 43.6),
                PegPoint(postX: 62.8, postY: 60.3, knobX: 80.6, knobY: 60.3),
            ]
        case .ukulele:
            [
                PegPoint(postX: 63.0, postY: 28.5, knobX: 82.2, knobY: 28.5),
                PegPoint(postX: 62.0, postY: 57.0, knobX: 81.2, knobY: 57.0),
            ]
        case .electric, .bass:
            []
        }
    }
}

private enum NoteDialState: Equatable {
    case idle
    case selected
    case tuned
    case sounding
    case locked
}

private struct MappedPeg: Identifiable {
    let index: Int
    let def: TuningStringDef
    let point: PegPoint
    var id: String { def.id }
}

/// Pure visibility rule for the tuning post halo on the headstock face.
/// Already-tuned state is shown exclusively on the floating note dial circle (never as a
/// redundant persistent circle on the tuning post itself).
public enum HeadstockPegIndicator {
    public static func showsPostHalo(isSelected: Bool, isMatched: Bool, isTuned _: Bool) -> Bool {
        isSelected || isMatched
    }
}

public enum HeadstockWoodKind: Sendable, Equatable {
    case rosewood
    case maple
    case scrollSpruce
}

public enum HeadstockSilhouette: Sendable, Equatable {
    case inline
    case paddle
    case scroll
    case triangular
    case banjo5
}

/// Pure routing & mirror-geometry rules shared by `HeadstockView` and unit tests.
public enum HeadstockRouting {
    public static func showsGuitarStyleSwitcher(preset: TuningPresetModel?) -> Bool {
        guard let preset else { return false }
        return preset.instrument == "guitar"
            && !preset.pairedCourses
            && preset.strings.count == 6
            && (preset.headstockType == "3x3" || preset.headstockType == "6inline")
    }

    public static func isMapleWood(preset: TuningPresetModel?) -> Bool {
        guard let preset else { return false }
        return preset.instrument == "bass" || preset.instrument == "double_bass"
    }

    public static func woodKind(preset: TuningPresetModel?) -> HeadstockWoodKind {
        guard let preset else { return .rosewood }
        if isMapleWood(preset: preset) {
            return .maple
        }
        switch preset.instrument {
        case "violin", "viola", "cello", "banjo", "mandolin", "cavaquinho", "balalaika":
            return .scrollSpruce
        default:
            return .rosewood
        }
    }

    public static func silhouette(for preset: TuningPresetModel?) -> HeadstockSilhouette {
        guard let preset else { return .paddle }
        switch preset.headstockType {
        case "2x1":
            return .triangular
        case "4x1":
            return .banjo5
        case "4inline", "5inline":
            return .inline
        case "3x2":
            return .scroll
        case "2x2":
            return preset.instrument == "ukulele" ? .paddle : .scroll
        case "6inline":
            return preset.strings.allSatisfy { $0.side == "left" } ? .inline : .paddle
        default:
            if preset.strings.count == 5 && preset.strings.allSatisfy({ $0.side == "left" }) {
                return .inline
            }
            return .paddle
        }
    }

    public static func usesExtendedWoodCanvas(preset: TuningPresetModel?) -> Bool {
        guard let preset, preset.headstockType != "none", !preset.strings.isEmpty else { return false }
        let is4InlineBass = preset.instrument == "bass" && preset.headstockType == "4inline" && preset.strings.count == 4
        let is2x2Ukulele = preset.instrument == "ukulele" && preset.headstockType == "2x2" && preset.strings.count == 4
        return !is4InlineBass && !is2x2Ukulele && !showsGuitarStyleSwitcher(preset: preset)
    }

    public static func showsOctaveOnDials(preset: TuningPresetModel?) -> Bool {
        guard let preset else { return false }
        return preset.pairedCourses || preset.headstockType == "6x6" || preset.headstockType == "4x4" || preset.strings.count >= TonusMetrics.pegDialCustomCompactThreshold
    }

    /// Maps an un-mirrored canvas percentage (`0..100`) to screen X after a single `.scaleEffect`.
    public static func canvasScreenX(rawPercent: CGFloat, width: CGFloat, leftHanded: Bool) -> CGFloat {
        let unmirroredX = width * rawPercent / 100.0
        return leftHanded ? (width - unmirroredX) : unmirroredX
    }

    /// Maps an overlay peg percentage (`0..100`) to screen X (pre-mirrored in Swift when `leftHanded`).
    public static func overlayScreenX(rawPercent: CGFloat, width: CGFloat, leftHanded: Bool) -> CGFloat {
        let effectivePercent = leftHanded ? (100.0 - rawPercent) : rawPercent
        return width * effectivePercent / 100.0
    }
}

/// Studio bare-wood headstock ported verbatim from `archive/spike-pwa` (`Headstock.tsx`),
/// supporting photorealistic headstocks for 6-string guitars (acoustic/electric/classical/minimal),
/// 4-string bass, and 2x2 ukulele, left-handed mirroring, glowing LED post halos,
/// expanding sound-pulse rings, and pure-letter / note+octave dials — plus studio-lit procedural
/// wood for `6x6` (12-string), `4x4` (8-str mandolin), `3x2` (5-str double bass), `4x1` (5-str banjo),
/// `2x1` (triangular balalaika), scroll `2x2` (violin family/cavaquinho/banjo/mandolin), and `custom` (1–12).
public struct HeadstockView: View {
    let store: TonusStore
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.dynamicTypeSize) private var dynamicTypeSize
    @ScaledMetric(relativeTo: .subheadline) private var allTunedSlotHeight: CGFloat = TonusMetrics.headstockAllTunedSlotHeight

    public init(store: TonusStore) {
        self.store = store
    }

    private var preset: TuningPresetModel? { store.currentPreset }
    private var strings: [TuningStringDef] { preset?.strings ?? [] }
    private var isGuitar: Bool { preset?.instrument == "guitar" && !(preset?.pairedCourses ?? false) }
    private var is4InlineBass: Bool { preset?.instrument == "bass" && preset?.headstockType == "4inline" && strings.count == 4 }
    private var is2x2Ukulele: Bool { preset?.instrument == "ukulele" && preset?.headstockType == "2x2" && strings.count == 4 }
    private var is6StringGuitarChoice: Bool {
        HeadstockRouting.showsGuitarStyleSwitcher(preset: preset)
    }
    private var showOctaveOnDials: Bool {
        HeadstockRouting.showsOctaveOnDials(preset: preset)
    }

    /// Returns a matching studio photo when the physical post count matches the preset exactly.
    private var photoKind: HeadstockPhotoKind? {
        if is4InlineBass { return .bass }
        if is2x2Ukulele { return .ukulele }
        if is6StringGuitarChoice {
            switch store.headstockStyle {
            case .acoustic: return .acoustic
            case .electric: return .electric
            case .classical: return .classical
            case .minimal: return .minimal
            }
        }
        return nil
    }

    private var hasPitch: Bool {
        !store.frame.micBlankActive && store.frame.signalState == .pitch && store.frame.frequencyHz > 0
    }

    private var tunedCount: Int {
        strings.filter { store.tunedStrings.contains($0.id) }.count
    }

    private func displayNote(_ str: TuningStringDef, includeOctave: Bool = false) -> String {
        let effMidi = store.effectiveMidi(for: str)
        let spelled = store.spelledNoteName(for: effMidi)
        if includeOctave {
            let effOct = Int(effMidi / 12) - 1
            return "\(spelled)\(effOct)"
        }
        if isGuitar && str.stringNumber == 1 && spelled == "E" {
            return "e"
        }
        return spelled
    }

    private func pegHelpText(_ str: TuningStringDef) -> String {
        let base = store.t("tuner", "pluckAndLockHelp", fallback: "Pluck reference tone and select string")
        guard store.tunerCapoFret > 0 else { return base }
        let openNote = store.spelledNoteName(for: str.midi)
        let soundingNote = store.spelledNoteName(for: store.effectiveMidi(for: str))
        let prefix = String(
            format: store.t("tuner", "capoPegA11y", fallback: "Capo %d · %@ → %@"),
            Int(store.tunerCapoFret),
            openNote,
            soundingNote
        )
        return "\(prefix) · \(base)"
    }

    private func pegA11yLabel(_ str: TuningStringDef) -> String {
        let text = displayNote(str)
        guard store.tunerCapoFret > 0 else {
            return "\(text) (\(str.label)\(str.octave))"
        }
        let effMidi = store.effectiveMidi(for: str)
        let effOct = Int(effMidi / 12) - 1
        let openName = "\(store.spelledNoteName(for: str.midi))\(str.octave)"
        let soundingName = "\(store.spelledNoteName(for: effMidi))\(effOct)"
        return String(
            format: store.t("tuner", "capoPegA11y", fallback: "Capo %d · %@ → %@"),
            Int(store.tunerCapoFret),
            openName,
            soundingName
        )
    }

    private func mirrored(_ pt: PegPoint) -> PegPoint {
        guard store.leftHanded else { return pt }
        return PegPoint(postX: 100 - pt.postX, postY: pt.postY, knobX: 100 - pt.knobX, knobY: pt.knobY)
    }

    private func mappedPhotoPegs(for kind: HeadstockPhotoKind) -> [MappedPeg] {
        let indexed = strings.enumerated().map { ($0.offset, $0.element) }
        let leftStrings: [(Int, TuningStringDef)]
        let rightStrings: [(Int, TuningStringDef)]
        if kind.isInline6 || kind.isInline4 {
            leftStrings = indexed.sorted { $0.1.stringNumber < $1.1.stringNumber }
            rightStrings = []
        } else {
            let bySideLeft = indexed.filter { $0.1.side == "left" }.sorted { $0.1.position > $1.1.position }
            let bySideRight = indexed.filter { $0.1.side != "left" }.sorted { $0.1.position > $1.1.position }
            if bySideLeft.count == kind.leftPoints.count && bySideRight.count == kind.rightPoints.count {
                leftStrings = bySideLeft
                rightStrings = bySideRight
            } else {
                // Partition 6-inline presets viewed on a 3x3 headstock cleanly by stringNumber (low 3 left, high 3 right)
                let descPitch = indexed.sorted { $0.1.stringNumber > $1.1.stringNumber }
                let split = min(kind.leftPoints.count, descPitch.count)
                leftStrings = Array(descPitch.prefix(split)).reversed()
                rightStrings = Array(descPitch.dropFirst(split))
            }
        }
        var out: [MappedPeg] = []
        for (i, item) in leftStrings.enumerated() where i < kind.leftPoints.count {
            out.append(MappedPeg(index: item.0, def: item.1, point: mirrored(kind.leftPoints[i])))
        }
        for (i, item) in rightStrings.enumerated() where i < kind.rightPoints.count {
            out.append(MappedPeg(index: item.0, def: item.1, point: mirrored(kind.rightPoints[i])))
        }
        return out
    }

    private func mappedExtendedPegs() -> (rawPegs: [MappedPeg], pegs: [MappedPeg], silhouette: HeadstockSilhouette, pairedLayout: Bool) {
        let indexed = strings.enumerated().map { ($0.offset, $0.element) }
        let hsType = preset?.headstockType ?? "custom"
        let silhouette = HeadstockRouting.silhouette(for: preset)
        var rawOut: [MappedPeg] = []
        var pairedLayout = false

        switch hsType {
        case "6x6":
            pairedLayout = true
            let leftStrings = indexed.filter { $0.1.side == "left" }.sorted { $0.1.position > $1.1.position }
            let rightStrings = indexed.filter { $0.1.side != "left" }.sorted { $0.1.position > $1.1.position }
            let ySlots: [CGFloat] = [15.5, 24.5, 39.5, 48.5, 63.5, 72.5]
            for (i, item) in leftStrings.enumerated() where i < ySlots.count {
                let y = ySlots[i]
                rawOut.append(MappedPeg(index: item.0, def: item.1, point: PegPoint(postX: 38.5, postY: y, knobX: 18.0, knobY: y)))
            }
            for (i, item) in rightStrings.enumerated() where i < ySlots.count {
                let y = ySlots[i]
                rawOut.append(MappedPeg(index: item.0, def: item.1, point: PegPoint(postX: 61.5, postY: y, knobX: 82.0, knobY: y)))
            }
        case "4x4":
            pairedLayout = true
            let leftStrings = indexed.filter { $0.1.side == "left" }.sorted { $0.1.position > $1.1.position }
            let rightStrings = indexed.filter { $0.1.side != "left" }.sorted { $0.1.position > $1.1.position }
            let ySlots: [CGFloat] = [20.5, 31.0, 52.0, 62.5]
            for (i, item) in leftStrings.enumerated() where i < ySlots.count {
                let y = ySlots[i]
                rawOut.append(MappedPeg(index: item.0, def: item.1, point: PegPoint(postX: 38.5, postY: y, knobX: 18.5, knobY: y)))
            }
            for (i, item) in rightStrings.enumerated() where i < ySlots.count {
                let y = ySlots[i]
                rawOut.append(MappedPeg(index: item.0, def: item.1, point: PegPoint(postX: 61.5, postY: y, knobX: 81.5, knobY: y)))
            }
        case "4x1":
            // 5-string banjo: 2x2 main pegs + short neck-edge drone peg (left, position 2)
            for item in indexed {
                let s = item.1
                let pt: PegPoint
                if s.side == "left" && s.position == 2 {
                    pt = PegPoint(postX: 35.5, postY: 74.5, knobX: 16.5, knobY: 74.5)
                } else if s.side == "left" && s.position == 1 {
                    pt = PegPoint(postX: 38.5, postY: 26.5, knobX: 19.0, knobY: 26.5)
                } else if s.side == "left" {
                    pt = PegPoint(postX: 38.5, postY: 49.5, knobX: 19.0, knobY: 49.5)
                } else if s.position == 1 {
                    pt = PegPoint(postX: 61.5, postY: 26.5, knobX: 81.0, knobY: 26.5)
                } else {
                    pt = PegPoint(postX: 61.5, postY: 49.5, knobX: 81.0, knobY: 49.5)
                }
                rawOut.append(MappedPeg(index: item.0, def: item.1, point: pt))
            }
        case "2x1":
            // Balalaika triangular headstock: 2 left + 1 right
            let leftStrings = indexed.filter { $0.1.side == "left" }.sorted { $0.1.position > $1.1.position }
            let rightStrings = indexed.filter { $0.1.side != "left" }.sorted { $0.1.position > $1.1.position }
            let leftY: [CGFloat] = [34.0, 56.0]
            for (i, item) in leftStrings.enumerated() where i < leftY.count {
                let y = leftY[i]
                rawOut.append(MappedPeg(index: item.0, def: item.1, point: PegPoint(postX: 39.5, postY: y, knobX: 19.5, knobY: y)))
            }
            for (i, item) in rightStrings.enumerated() {
                let y = rightStrings.count == 1 ? 45.0 : (34.0 + CGFloat(i) * 22.0)
                rawOut.append(MappedPeg(index: item.0, def: item.1, point: PegPoint(postX: 60.5, postY: y, knobX: 80.5, knobY: y)))
            }
        case "3x2":
            let leftStrings = indexed.filter { $0.1.side == "left" }.sorted { $0.1.position > $1.1.position }
            let rightStrings = indexed.filter { $0.1.side != "left" }.sorted { $0.1.position > $1.1.position }
            let leftY: [CGFloat] = [23.0, 42.5, 62.0]
            let rightY: [CGFloat] = [31.5, 53.5]
            for (i, item) in leftStrings.enumerated() where i < leftY.count {
                let y = leftY[i]
                rawOut.append(MappedPeg(index: item.0, def: item.1, point: PegPoint(postX: 38.5, postY: y, knobX: 19.5, knobY: y)))
            }
            for (i, item) in rightStrings.enumerated() where i < rightY.count {
                let y = rightY[i]
                rawOut.append(MappedPeg(index: item.0, def: item.1, point: PegPoint(postX: 61.5, postY: y, knobX: 80.5, knobY: y)))
            }
        default:
            if silhouette == .inline {
                let sorted = indexed.sorted { $0.1.stringNumber < $1.1.stringNumber }
                let n = max(1, sorted.count)
                for (i, item) in sorted.enumerated() {
                    let frac = n <= 1 ? 0.5 : CGFloat(i) / CGFloat(n - 1)
                    let postX = 55.0 - frac * 16.5
                    let postY = 17.5 + frac * 50.0
                    let knobX = postX - 21.5
                    rawOut.append(MappedPeg(index: item.0, def: item.1, point: PegPoint(postX: postX, postY: postY, knobX: knobX, knobY: postY)))
                }
            } else {
                let leftStrings = indexed.filter { $0.1.side == "left" }.sorted { $0.1.position > $1.1.position }
                let rightStrings = indexed.filter { $0.1.side != "left" }.sorted { $0.1.position > $1.1.position }
                let nl = max(1, leftStrings.count)
                let nr = max(1, rightStrings.count)
                pairedLayout = preset?.pairedCourses == true
                for (i, item) in leftStrings.enumerated() {
                    let frac = nl <= 1 ? 0.5 : CGFloat(i) / CGFloat(nl - 1)
                    let topY: CGFloat = nl >= 5 ? 16.0 : 21.5
                    let spanY: CGFloat = nl >= 5 ? 55.0 : 42.0
                    let postY = topY + frac * spanY
                    rawOut.append(MappedPeg(index: item.0, def: item.1, point: PegPoint(postX: 38.5, postY: postY, knobX: 19.0, knobY: postY)))
                }
                for (i, item) in rightStrings.enumerated() {
                    let frac = nr <= 1 ? 0.5 : CGFloat(i) / CGFloat(nr - 1)
                    let topY: CGFloat = nr >= 5 ? 16.0 : 21.5
                    let spanY: CGFloat = nr >= 5 ? 55.0 : 42.0
                    let postY = topY + frac * spanY
                    rawOut.append(MappedPeg(index: item.0, def: item.1, point: PegPoint(postX: 61.5, postY: postY, knobX: 81.0, knobY: postY)))
                }
            }
        }
        let overlayOut = rawOut.map { MappedPeg(index: $0.index, def: $0.def, point: mirrored($0.point)) }
        return (rawOut, overlayOut, silhouette, pairedLayout)
    }

    public var body: some View {
        TonusCard(palette: store.palette) {
            VStack(spacing: TonusMetrics.spaceSM) {
                headerRow
                if preset?.headstockType == "none" || strings.isEmpty {
                    chromaticEmptyState
                } else {
                    if is6StringGuitarChoice {
                        styleSwitcher
                    }
                    ZStack {
                        if store.isAllTuned {
                            allTunedBanner
                        }
                    }
                    .frame(minHeight: allTunedSlotHeight)
                    headstockStage
                        .environment(\.layoutDirection, .leftToRight)
                    Spacer(minLength: TonusMetrics.spaceZero)
                    bottomNoteStrip
                        .environment(\.layoutDirection, .leftToRight)
                }
            }
            .padding(.horizontal, TonusMetrics.spaceLG)
            .padding(.vertical, TonusMetrics.spaceMD)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        }
    }

    private var headerRow: some View {
        HStack(spacing: TonusMetrics.spaceSM) {
            VStack(alignment: .leading, spacing: TonusMetrics.spaceXXS) {
                Text(preset.map { store.localizedPresetName($0) } ?? store.t("headstock", store.headstockStyle.rawValue, fallback: "Headstock"))
                    .font(.subheadline.weight(.semibold))
                    .lineLimit(1)
                if !strings.isEmpty {
                    Text(verbatim: "\(store.t("tuner", "tunedProgress", fallback: "Tuned")) \(tunedCount)/\(strings.count) · \(store.t("tuner", "tapPegHint", fallback: "Tap peg to hear"))")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .monospacedDigit()
                        .lineLimit(dynamicTypeSize.isAccessibilitySize ? 2 : 1)
                        .minimumScaleFactor(0.8)
                }
            }
            Spacer(minLength: TonusMetrics.spaceXS)
            HeadstockAutoModeButton(
                autoMode: store.autoMode,
                tint: store.autoMode ? store.palette.accentBright : .secondary,
                label: store.autoMode ? store.t("tuner", "autoMode", fallback: "Auto") : store.t("tuner", "manualMode", fallback: "Lock"),
                helpText: store.t("tuner", "autoModeHelp", fallback: "Toggle automatic string detection or manual string lock")
            ) {
                store.autoMode.toggle()
                store.syncEngine()
            }
        }
    }

    private var allTunedBanner: some View {
        HStack(spacing: TonusMetrics.spaceSM) {
            Image(systemName: "checkmark.seal.fill")
                .foregroundStyle(store.palette.accentBright)
            Text(store.t("tuner", "allTuned", fallback: "All Tuned!"))
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(store.palette.accentBright)
                .lineLimit(1)
                .minimumScaleFactor(0.8)
            Spacer(minLength: TonusMetrics.spaceXS)
            Button(store.t("tuner", "resetTunedShort", fallback: "Reset")) {
                store.resetTunedStrings()
            }
            .buttonStyle(.bordered)
            .controlSize(.small)
            .help(store.t("tuner", "resetTunedHelp", fallback: "Reset tuned markers"))
        }
        .padding(.horizontal, TonusMetrics.spaceMD)
        .padding(.vertical, TonusMetrics.spaceXS)
        .frame(minHeight: allTunedSlotHeight)
        .background(
            RoundedRectangle(cornerRadius: TonusMetrics.radiusSM, style: .continuous)
                .fill(store.palette.accentSoft)
        )
        .overlay(
            RoundedRectangle(cornerRadius: TonusMetrics.radiusSM, style: .continuous)
                .strokeBorder(store.palette.accentBright.opacity(TonusMetrics.opacityMedium), lineWidth: TonusMetrics.hairline)
        )
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("all-tuned-banner")
    }

    private var styleSwitcher: some View {
        let selection = Binding(
            get: { store.headstockStyle },
            set: { styleId in
                if reduceMotion {
                    store.headstockStyle = styleId
                } else {
                    withAnimation(.easeOut(duration: TonusMetrics.headstockStyleAnimDuration)) {
                        store.headstockStyle = styleId
                    }
                }
                store.saveState()
            }
        )
        return ViewThatFits(in: .horizontal) {
            Picker(store.t("settings", "headstockStyle", fallback: "Headstock Style"), selection: selection) {
                ForEach(TonusHeadstockStyle.allCases) { styleId in
                    Text(store.t("headstock", styleId.rawValue, fallback: styleId.rawValue.capitalized))
                        .tag(styleId)
                }
            }
            .pickerStyle(.segmented)
            .controlSize(.small)
            .labelsHidden()
            .fixedSize(horizontal: true, vertical: false)

            Picker(store.t("settings", "headstockStyle", fallback: "Headstock Style"), selection: selection) {
                ForEach(TonusHeadstockStyle.allCases) { styleId in
                    Text(store.t("headstock", styleId.rawValue, fallback: styleId.rawValue.capitalized))
                        .tag(styleId)
                }
            }
            .pickerStyle(.menu)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private var chromaticEmptyState: some View {
        VStack(spacing: TonusMetrics.spaceMD) {
            Image(systemName: "waveform.path")
                .font(.largeTitle)
                .foregroundStyle(store.palette.accentBright)
            Text(store.t("tuner", "chromaticTitle", fallback: store.t("instruments", "chromatic", fallback: "Chromatic")))
                .font(.title3.weight(.semibold))
            Text(store.t("tuner", "chromaticDesc", fallback: "Detects every semitone across C – B automatically."))
                .font(.callout)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
                .frame(maxWidth: TonusMetrics.headstockEmptyDescMaxWidth)
            Text(verbatim: "A4 = \(Int(store.a4Hz)) Hz")
                .font(.caption.monospacedDigit())
                .foregroundStyle(.tertiary)
        }
        .frame(maxWidth: .infinity, minHeight: TonusMetrics.headstockMinHeight)
    }

    private var headstockStage: some View {
        let photo = photoKind
        let ext = photo == nil ? mappedExtendedPegs() : nil
        let pegs = photo.map { mappedPhotoPegs(for: $0) } ?? ext!.pegs
        let bgColor = photo?.studioBg ?? (ext!.silhouette == .inline ? TonusStudioColor.studioBgBass : TonusStudioColor.studioBgMinimal)
        let woodKind = HeadstockRouting.woodKind(preset: preset)

        return GeometryReader { geo in
            let w = geo.size.width
            let h = geo.size.height
            let dialSize: CGFloat = {
                if let photo { return photo.dialDiameter }
                if showOctaveOnDials || ext!.pairedLayout {
                    return min(TonusMetrics.pegDialPairedBaseDiameter, max(TonusMetrics.pegDialPairedMinDiameter, h * TonusMetrics.pegDialPairedHeightRatio))
                }
                return strings.count >= 7 ? TonusMetrics.pegDialExtendedDiameter : TonusMetrics.pegDialFourPegDiameter
            }()
            ZStack {
                bgColor

                if let photo {
                    Image(photo.imageName)
                        .resizable()
                        .aspectRatio(contentMode: .fill)
                        .frame(width: w, height: h)
                        .scaleEffect(x: store.leftHanded ? -1 : 1, y: 1)
                        .allowsHitTesting(false)
                } else {
                    ExtendedRangeWoodCanvas(
                        silhouette: ext!.silhouette,
                        woodKind: woodKind,
                        leftHanded: store.leftHanded,
                        pegs: ext!.rawPegs
                    )
                    .allowsHitTesting(false)
                }

                // Soft studio edge vignette matching spike Headstock.tsx
                RadialGradient(
                    stops: [
                        .init(color: .clear, location: TonusMetrics.headstockVignetteStart),
                        .init(color: TonusStudioColor.vignetteEdge, location: 1.0),
                    ],
                    center: UnitPoint(x: 0.5, y: TonusMetrics.headstockVignetteCenterY),
                    startRadius: 0,
                    endRadius: max(w, h) * TonusMetrics.headstockVignetteRadiusFactor
                )
                .allowsHitTesting(false)

                // Glowing LED halo directly over each tuning post on the wood face
                ForEach(pegs) { peg in
                    postHalo(peg: peg)
                        .position(x: w * peg.point.postX / 100.0, y: h * peg.point.postY / 100.0)
                }

                // Floating note dials (note+octave on paired / high-string-count presets)
                ForEach(pegs) { peg in
                    noteDialButton(peg: peg, size: dialSize, showOctave: showOctaveOnDials)
                        .position(x: w * peg.point.knobX / 100.0, y: h * peg.point.knobY / 100.0)
                }
            }
            .frame(width: w, height: h)
        }
        .aspectRatio(TonusMetrics.headstockPhotoAspect, contentMode: .fit)
        .frame(maxWidth: TonusMetrics.headstockMaxWidth)
        .clipShape(RoundedRectangle(cornerRadius: TonusMetrics.radiusLG, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: TonusMetrics.radiusLG, style: .continuous)
                .strokeBorder(TonusStudioColor.headstockBorder, lineWidth: TonusMetrics.hairline)
        )
        .shadow(color: .black.opacity(TonusMetrics.opacityMedium), radius: TonusMetrics.headstockShadowRadius, x: 0, y: TonusMetrics.headstockShadowY)
        .frame(maxWidth: .infinity)
    }

    private func postHalo(peg: MappedPeg) -> some View {
        let isSelected = !store.autoMode && store.selectedStringIndex == peg.index
        let isMatched = store.frame.matchedStringIndex == Int32(peg.index) && hasPitch
        let isTuned = store.tunedStrings.contains(peg.def.id)
        let isJustPlucked = store.pegPulseStringId == peg.def.id
        let showStrong = isMatched && hasPitch
        let ringColor: Color = (isMatched && store.frame.inTune)
            ? store.palette.inTuneColor
            : showStrong
                ? store.palette.flatIndicator
                : isSelected
                    ? TonusStudioColor.pegSelectedFill
                    : .clear
        let haloVisible = HeadstockPegIndicator.showsPostHalo(
            isSelected: isSelected,
            isMatched: isMatched,
            isTuned: isTuned
        )

        return Button {
            store.pluckString(peg.def, index: peg.index)
        } label: {
            ZStack {
                if !reduceMotion && (showStrong || isJustPlucked) {
                    TonusSoundPulseRing(
                        color: ringColor == .clear ? store.palette.accentBright : ringColor,
                        lineWidth: TonusMetrics.strokeMed,
                        size: TonusMetrics.headstockPostHaloPulseSize,
                        repeats: showStrong
                    )
                    .id(isJustPlucked ? "pulse-\(peg.def.id)-\(store.pegPulseKey)" : "hum-\(peg.def.id)")
                }
                Circle()
                    .strokeBorder(ringColor, lineWidth: TonusMetrics.strokeMed)
                    .frame(width: TonusMetrics.pegPostHaloSize, height: TonusMetrics.pegPostHaloSize)
                    .shadow(
                        color: (showStrong || (isMatched && store.frame.inTune))
                            ? ringColor.opacity(TonusMetrics.headstockDialShadowOpacity + 0.38)
                            : (isSelected ? Color.white.opacity(TonusMetrics.opacityMedium) : .clear),
                        radius: (showStrong || (isMatched && store.frame.inTune)) ? TonusMetrics.headstockPostShadowActiveRadius : TonusMetrics.headstockPostShadowIdleRadius
                    )
                    .opacity(haloVisible ? 0.95 : 0)
            }
            .frame(width: TonusMetrics.touchMin, height: TonusMetrics.touchMin)
            .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .help(pegHelpText(peg.def))
        .accessibilityLabel(pegA11yLabel(peg.def))
    }

    private func noteDialButton(peg: MappedPeg, size: CGFloat, showOctave: Bool) -> some View {
        let isSelected = !store.autoMode && store.selectedStringIndex == peg.index
        let isMatched = store.frame.matchedStringIndex == Int32(peg.index) && hasPitch
        let isTuned = store.tunedStrings.contains(peg.def.id)
        let dialState: NoteDialState =
            (isMatched && store.frame.inTune) ? .locked
            : isMatched ? .sounding
            : isSelected ? .selected
            : isTuned ? .tuned
            : .idle

        let text = displayNote(peg.def, includeOctave: showOctave)
        let glowColor: Color = switch dialState {
        case .locked: store.palette.inTuneColor.opacity(TonusMetrics.opacityStrong)
        case .sounding: TonusStudioColor.pegSoundingFill.opacity(TonusMetrics.opacityMedium)
        case .tuned: store.palette.pegTunedStroke.opacity(TonusMetrics.opacityMedium)
        default: .clear
        }

        return Button {
            store.pluckString(peg.def, index: peg.index)
        } label: {
            NotePegDialView(
                noteText: text,
                state: dialState,
                palette: store.palette,
                diameter: size,
                compactLabel: showOctave
            )
            .shadow(color: glowColor, radius: glowColor == .clear ? 0 : TonusMetrics.headstockDialShadowRadius)
        }
        .buttonStyle(PegDialPressStyle())
        .help(pegHelpText(peg.def))
        .accessibilityLabel(pegA11yLabel(peg.def))
        .accessibilityAddTraits(isTuned ? .isSelected : [])
    }

    private var bottomNoteStrip: some View {
        let isPaired = preset?.pairedCourses == true
        return VStack(spacing: TonusMetrics.spaceSM) {
            if isPaired {
                TonusFlowLayout(
                    spacing: TonusMetrics.spaceXS,
                    lineSpacing: TonusMetrics.spaceXS,
                    alignment: .center
                ) {
                    pairedBottomCourseChips
                }
                .frame(maxWidth: .infinity)
            } else {
                let chipSpacing = strings.count > 6 ? TonusMetrics.headstockCompactNoteChipSpacing : TonusMetrics.spaceXS
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: chipSpacing) {
                        bottomNoteChips
                    }
                    .fixedSize(horizontal: true, vertical: false)

                    TonusFlowLayout(
                        spacing: chipSpacing,
                        lineSpacing: TonusMetrics.spaceXS,
                        alignment: .center
                    ) {
                        bottomNoteChips
                    }
                }
                .frame(maxWidth: .infinity)
            }
        }
    }

    @ViewBuilder
    private var pairedBottomCourseChips: some View {
        let courses = TuningCatalogHelper.groupedCourses(for: strings)
        ForEach(Array(courses.enumerated()), id: \.offset) { _, group in
            HStack(spacing: TonusMetrics.pairedChipGap) {
                ForEach(group, id: \.string.id) { entry in
                    let idx = entry.index
                    let s = entry.string
                    let active = !store.autoMode && store.selectedStringIndex == idx
                    let isTuned = store.tunedStrings.contains(s.id)
                    let isMatched = store.frame.matchedStringIndex == Int32(idx) && hasPitch
                    let isLocked = isMatched && store.frame.inTune
                    Button {
                        store.pluckString(s, index: idx)
                    } label: {
                        Text(displayNote(s, includeOctave: true))
                            .font(.system(size: TonusMetrics.pairedChipFontSize, weight: .semibold, design: .rounded))
                            .lineLimit(1)
                            .frame(minWidth: TonusMetrics.pairedChipSubMinWidth, minHeight: TonusMetrics.pairedChipMinHeight)
                            .padding(.horizontal, TonusMetrics.spaceXS)
                            .foregroundStyle(
                                isLocked
                                    ? store.palette.inTuneColor
                                    : active
                                        ? store.palette.accentBright
                                        : isTuned
                                            ? store.palette.accent
                                            : .secondary
                            )
                            .background(
                                RoundedRectangle(cornerRadius: TonusMetrics.radiusXS, style: .continuous)
                                    .fill(isLocked ? store.palette.inTuneSoft : (active ? store.palette.accentSoft : .clear))
                            )
                    }
                    .buttonStyle(.plain)
                    .help(pegHelpText(s))
                    .accessibilityLabel(pegA11yLabel(s))
                    .accessibilityIdentifier("headstock-chip-\(s.id)")
                }
            }
            .padding(TonusMetrics.spaceXXS)
            .background(
                RoundedRectangle(cornerRadius: TonusMetrics.radiusSM, style: .continuous)
                    .fill(store.palette.wellTop.opacity(store.palette.cardOpacity))
            )
            .overlay(
                RoundedRectangle(cornerRadius: TonusMetrics.radiusSM, style: .continuous)
                    .strokeBorder(store.palette.borderSubtle, lineWidth: TonusMetrics.hairline)
            )
        }
    }

    @ViewBuilder
    private var bottomNoteChips: some View {
        let includeOct = strings.count >= TonusMetrics.pegDialCustomCompactThreshold || preset?.isCustomPreset == true
        ForEach(Array(strings.enumerated()), id: \.element.id) { idx, s in
            let active = !store.autoMode && store.selectedStringIndex == idx
            let isTuned = store.tunedStrings.contains(s.id)
            let isMatched = store.frame.matchedStringIndex == Int32(idx) && hasPitch
            let isLocked = isMatched && store.frame.inTune
            Button {
                store.pluckString(s, index: idx)
            } label: {
                Text(displayNote(s, includeOctave: includeOct))
                    .font(.system(size: TonusMetrics.headstockNoteChipFontSize, weight: .semibold, design: .rounded))
                    .lineLimit(1)
                    .frame(
                        minWidth: strings.count > 6 ? TonusMetrics.headstockCompactNoteChipMinWidth : TonusMetrics.headstockNoteChipMinWidth,
                        minHeight: TonusMetrics.headstockStyleMinHeight
                    )
                    .padding(.horizontal, strings.count > 6 ? TonusMetrics.headstockCompactNoteChipPadH : TonusMetrics.spaceXS)
                    .foregroundStyle(
                        isLocked
                            ? store.palette.inTuneColor
                            : active
                                ? store.palette.accentBright
                                : isTuned
                                    ? store.palette.accent
                                    : .secondary
                    )
                    .background(
                        RoundedRectangle(cornerRadius: TonusMetrics.radiusSM, style: .continuous)
                            .fill(isLocked ? store.palette.inTuneSoft : (active ? store.palette.accentSoft : .clear))
                    )
            }
            .buttonStyle(.plain)
            .help(pegHelpText(s))
            .accessibilityLabel(pegA11yLabel(s))
        }
    }
}

private struct HeadstockAutoModeButton: View {
    let autoMode: Bool
    let tint: Color
    let label: String
    let helpText: String
    let action: () -> Void
    @State private var isHovered = false

    var body: some View {
        Button(action: action) {
            Image(systemName: autoMode ? "scope" : "lock.fill")
                .font(.system(size: TonusMetrics.headstockAutoIconSize, weight: .semibold))
                .foregroundStyle(tint)
                .frame(width: TonusMetrics.headstockAutoButtonSize, height: TonusMetrics.headstockAutoButtonSize)
                .background(
                    Circle()
                        .fill(isHovered ? Color.primary.opacity(TonusMetrics.opacitySubtle) : .clear)
                )
                .contentShape(Rectangle())
        }
        .buttonStyle(PegDialPressStyle())
        .onHover { isHovered = $0 }
        .help(helpText)
        .accessibilityLabel(label)
        .accessibilityIdentifier("headstock-auto-toggle")
    }
}

private struct PegDialPressStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? TonusMetrics.headstockPressScale : 1.0)
            .animation(.easeOut(duration: TonusMetrics.headstockPressDuration), value: configuration.isPressed)
    }
}

private struct NotePegDialView: View {
    let noteText: String
    let state: NoteDialState
    let palette: TonusPalette
    let diameter: CGFloat
    var compactLabel: Bool = false

    private var fill: Color {
        switch state {
        case .locked: palette.inTuneColor
        case .sounding: TonusStudioColor.pegSoundingFill
        case .selected: TonusStudioColor.pegSelectedFill
        case .tuned: TonusStudioColor.pegTunedFill
        case .idle: TonusStudioColor.pegIdleFill
        }
    }

    private var outerStroke: Color {
        switch state {
        case .locked: palette.inTuneColor
        case .sounding: TonusStudioColor.pegSoundingStroke
        case .selected: TonusStudioColor.pegSelectedFill
        case .tuned: palette.pegTunedStroke
        case .idle: TonusStudioColor.pegIdleStroke
        }
    }

    private var textColor: Color {
        switch state {
        case .locked: palette.inTuneContrast
        case .sounding: TonusStudioColor.pegSoundingText
        case .selected: TonusStudioColor.pegSelectedText
        case .tuned: palette.pegTunedText
        case .idle: TonusStudioColor.pegIdleText
        }
    }

    var body: some View {
        let scale = diameter / TonusMetrics.pegDialBaseDiameter
        let strokeW: CGFloat = (state == .locked || state == .sounding || state == .selected)
            ? TonusMetrics.pegDialStrokeActive * scale
            : (state == .tuned ? TonusMetrics.pegDialStrokeTuned * scale : TonusMetrics.pegDialStrokeIdle * scale)
        let fontBase: CGFloat = noteText.count > 1 ? TonusMetrics.pegDialFontMulti : TonusMetrics.pegDialFontSingle
        let dialFontSize: CGFloat = compactLabel
            ? TonusMetrics.pegDialPairedFontSize
            : fontBase * scale

        ZStack {
            Circle()
                .fill(TonusStudioColor.pegBacking)
                .frame(width: TonusMetrics.pegDialOuterDiameter * scale, height: TonusMetrics.pegDialOuterDiameter * scale)
                .overlay(
                    Circle().strokeBorder(outerStroke, lineWidth: max(TonusMetrics.hairline, strokeW))
                )
            Circle()
                .fill(fill)
                .frame(width: TonusMetrics.pegDialInnerDiameter * scale, height: TonusMetrics.pegDialInnerDiameter * scale)

            // Subtle upper specular highlight arc
            Path { p in
                p.addArc(
                    center: CGPoint(x: diameter * 0.5, y: diameter * 0.5),
                    radius: TonusMetrics.pegDialSpecRadius * scale,
                    startAngle: .degrees(TonusMetrics.pegDialSpecStartDeg),
                    endAngle: .degrees(TonusMetrics.pegDialSpecEndDeg),
                    clockwise: false
                )
            }
            .stroke(
                state == .selected ? TonusStudioColor.pegSpecularArcSelected : TonusStudioColor.pegSpecularArc,
                style: StrokeStyle(lineWidth: max(TonusMetrics.hairline, TonusMetrics.strokeThin * scale), lineCap: .round)
            )
            .frame(width: diameter, height: diameter)

            Text(noteText)
                .font(.system(size: dialFontSize, weight: .bold, design: .rounded))
                .foregroundStyle(textColor)
                .minimumScaleFactor(TonusMetrics.headstockDialMinScaleFactor)
                .lineLimit(1)
        }
        .frame(width: diameter, height: diameter)
        .shadow(color: .black.opacity(TonusMetrics.headstockDialShadowOpacity), radius: TonusMetrics.pegDialShadowRadius, x: TonusMetrics.spaceZero, y: TonusMetrics.pegDialShadowY)
    }
}

/// Reusable expanding pulse halo ring matching spike `.animate-sound-pulse`.
struct TonusSoundPulseRing: View {
    let color: Color
    let lineWidth: CGFloat
    let size: CGFloat
    let repeats: Bool

    @State private var expanded = false

    var body: some View {
        Circle()
            .strokeBorder(color, lineWidth: lineWidth)
            .frame(width: size, height: size)
            .scaleEffect(expanded ? 1.65 : 0.82)
            .opacity(expanded ? 0.0 : 0.55)
            .onAppear {
                let anim = Animation.timingCurve(0.16, 1.0, 0.3, 1.0, duration: 0.95)
                withAnimation(repeats ? anim.repeatForever(autoreverses: false) : anim) {
                    expanded = true
                }
            }
            .allowsHitTesting(false)
    }
}

/// Studio-lit procedural wood headstock covering `6x6`, `4x4`, `3x2`, `4x1`, `2x1` (triangular),
/// scroll `2x2` (violin family / banjo 4 / mandolin 4 / cavaquinho), `5inline`, `6inline`, and `custom` (1–12).
private struct ExtendedRangeWoodCanvas: View {
    let silhouette: HeadstockSilhouette
    let woodKind: HeadstockWoodKind
    let leftHanded: Bool
    let pegs: [MappedPeg]

    var body: some View {
        Canvas { ctx, size in
            let w = size.width
            let h = size.height
            let cx = w * 0.5
            let nutY = silhouette == .banjo5 ? h * 0.64 : h * 0.84
            let nutHalfW: CGFloat = silhouette == .inline ? w * 0.145 : (silhouette == .triangular ? w * 0.13 : w * 0.165)

            var bodyPath = Path()
            switch silhouette {
            case .inline:
                bodyPath.move(to: CGPoint(x: cx - nutHalfW, y: h))
                bodyPath.addLine(to: CGPoint(x: cx - nutHalfW, y: nutY))
                bodyPath.addQuadCurve(to: CGPoint(x: w * 0.25, y: h * 0.72), control: CGPoint(x: w * 0.33, y: h * 0.78))
                bodyPath.addLine(to: CGPoint(x: w * 0.44, y: h * 0.08))
                bodyPath.addCurve(
                    to: CGPoint(x: w * 0.72, y: h * 0.14),
                    control1: CGPoint(x: w * 0.49, y: h * 0.02),
                    control2: CGPoint(x: w * 0.74, y: h * 0.04)
                )
                bodyPath.addCurve(
                    to: CGPoint(x: w * 0.71, y: h * 0.42),
                    control1: CGPoint(x: w * 0.62, y: h * 0.25),
                    control2: CGPoint(x: w * 0.73, y: h * 0.30)
                )
                bodyPath.addQuadCurve(to: CGPoint(x: cx + nutHalfW, y: nutY), control: CGPoint(x: w * 0.67, y: h * 0.65))
                bodyPath.addLine(to: CGPoint(x: cx + nutHalfW, y: h))
                bodyPath.closeSubpath()
            case .triangular:
                bodyPath.move(to: CGPoint(x: cx - nutHalfW, y: h))
                bodyPath.addLine(to: CGPoint(x: cx - nutHalfW, y: nutY))
                bodyPath.addLine(to: CGPoint(x: w * 0.26, y: h * 0.22))
                bodyPath.addQuadCurve(to: CGPoint(x: w * 0.74, y: h * 0.22), control: CGPoint(x: cx, y: h * 0.12))
                bodyPath.addLine(to: CGPoint(x: cx + nutHalfW, y: nutY))
                bodyPath.addLine(to: CGPoint(x: cx + nutHalfW, y: h))
                bodyPath.closeSubpath()
            case .banjo5:
                bodyPath.move(to: CGPoint(x: cx - nutHalfW, y: h))
                bodyPath.addLine(to: CGPoint(x: cx - nutHalfW, y: h * 0.80))
                bodyPath.addQuadCurve(to: CGPoint(x: cx - nutHalfW - TonusMetrics.headstockBanjoShelfRadius, y: h * 0.74), control: CGPoint(x: cx - nutHalfW - TonusMetrics.headstockBanjoShelfRadius, y: h * 0.78))
                bodyPath.addQuadCurve(to: CGPoint(x: cx - nutHalfW, y: h * 0.68), control: CGPoint(x: cx - nutHalfW - TonusMetrics.headstockBanjoShelfRadius, y: h * 0.69))
                bodyPath.addLine(to: CGPoint(x: cx - nutHalfW, y: nutY))
                bodyPath.addQuadCurve(to: CGPoint(x: w * 0.28, y: h * 0.56), control: CGPoint(x: w * 0.30, y: h * 0.60))
                bodyPath.addLine(to: CGPoint(x: w * 0.27, y: h * 0.14))
                bodyPath.addQuadCurve(to: CGPoint(x: w * 0.73, y: h * 0.14), control: CGPoint(x: cx, y: h * 0.08))
                bodyPath.addLine(to: CGPoint(x: w * 0.72, y: h * 0.56))
                bodyPath.addQuadCurve(to: CGPoint(x: cx + nutHalfW, y: nutY), control: CGPoint(x: w * 0.70, y: h * 0.60))
                bodyPath.addLine(to: CGPoint(x: cx + nutHalfW, y: h))
                bodyPath.closeSubpath()
            case .scroll:
                bodyPath.move(to: CGPoint(x: cx - nutHalfW, y: h))
                bodyPath.addLine(to: CGPoint(x: cx - nutHalfW, y: nutY))
                bodyPath.addLine(to: CGPoint(x: w * 0.29, y: h * 0.68))
                bodyPath.addLine(to: CGPoint(x: w * 0.29, y: h * 0.20))
                bodyPath.addCurve(
                    to: CGPoint(x: cx - w * TonusMetrics.headstockScrollFinialScale, y: h * 0.06),
                    control1: CGPoint(x: w * 0.29, y: h * 0.12),
                    control2: CGPoint(x: cx - w * 0.14, y: h * 0.06)
                )
                bodyPath.addQuadCurve(to: CGPoint(x: cx + w * TonusMetrics.headstockScrollFinialScale, y: h * 0.06), control: CGPoint(x: cx, y: h * 0.02))
                bodyPath.addCurve(
                    to: CGPoint(x: w * 0.71, y: h * 0.20),
                    control1: CGPoint(x: cx + w * 0.14, y: h * 0.06),
                    control2: CGPoint(x: w * 0.71, y: h * 0.12)
                )
                bodyPath.addLine(to: CGPoint(x: w * 0.71, y: h * 0.68))
                bodyPath.addLine(to: CGPoint(x: cx + nutHalfW, y: nutY))
                bodyPath.addLine(to: CGPoint(x: cx + nutHalfW, y: h))
                bodyPath.closeSubpath()
            case .paddle:
                bodyPath.move(to: CGPoint(x: cx - nutHalfW, y: h))
                bodyPath.addLine(to: CGPoint(x: cx - nutHalfW, y: nutY))
                bodyPath.addQuadCurve(to: CGPoint(x: w * 0.28, y: h * 0.68), control: CGPoint(x: w * 0.32, y: h * 0.76))
                bodyPath.addLine(to: CGPoint(x: w * 0.25, y: h * 0.12))
                bodyPath.addQuadCurve(to: CGPoint(x: w * 0.75, y: h * 0.12), control: CGPoint(x: cx, y: h * 0.09))
                bodyPath.addLine(to: CGPoint(x: w * 0.72, y: h * 0.68))
                bodyPath.addQuadCurve(to: CGPoint(x: cx + nutHalfW, y: nutY), control: CGPoint(x: w * 0.68, y: h * 0.76))
                bodyPath.addLine(to: CGPoint(x: cx + nutHalfW, y: h))
                bodyPath.closeSubpath()
            }

            let woodGrad: Gradient = switch woodKind {
            case .maple:
                Gradient(colors: [TonusStudioColor.woodMapleTop, TonusStudioColor.woodMapleMid, TonusStudioColor.woodMapleDark])
            case .scrollSpruce:
                Gradient(colors: [TonusStudioColor.woodSpruceTop, TonusStudioColor.woodSpruceMid, TonusStudioColor.woodSpruceDark])
            case .rosewood:
                Gradient(colors: [TonusStudioColor.woodRosewoodTop, TonusStudioColor.woodRosewoodMid, TonusStudioColor.woodEbonyMid])
            }
            ctx.fill(bodyPath, with: .linearGradient(woodGrad, startPoint: CGPoint(x: w * 0.25, y: h * 0.08), endPoint: CGPoint(x: w * 0.75, y: h * 0.88)))

            // Subtle vertical wood grain striations
            ctx.drawLayer { layer in
                layer.clip(to: bodyPath)
                let grainColor = woodKind == .maple ? Color.black.opacity(0.08) : Color.white.opacity(0.035)
                for idx in 0..<TonusMetrics.headstockGrainCount {
                    let gx = w * 0.22 + CGFloat(idx) * (w * 0.56 / CGFloat(TonusMetrics.headstockGrainCount))
                    var g = Path()
                    g.move(to: CGPoint(x: gx, y: 0))
                    g.addCurve(
                        to: CGPoint(x: gx + sin(CGFloat(idx) * 0.7) * TonusMetrics.spaceXS, y: h),
                        control1: CGPoint(x: gx - TonusMetrics.strokeBold, y: h * 0.35),
                        control2: CGPoint(x: gx + TonusMetrics.strokeBold, y: h * 0.70)
                    )
                    layer.stroke(g, with: .color(grainColor), lineWidth: idx % 3 == 0 ? TonusMetrics.headstockGrainHeavyWidth : TonusMetrics.headstockGrainLightWidth)
                }
            }

            // Cream / amber edge binding
            ctx.stroke(
                bodyPath,
                with: .color(woodKind == .maple ? TonusStudioColor.woodMapleDark.opacity(TonusMetrics.opacityStrong) : TonusStudioColor.woodBindingCream.opacity(TonusMetrics.opacityStrong)),
                lineWidth: TonusMetrics.woodBindingLineWidth
            )

            // Paired-course bracket connectors linking 2-string courses visually
            var courseBuckets: [Int: [MappedPeg]] = [:]
            for peg in pegs {
                if let cid = peg.def.courseId {
                    courseBuckets[cid, default: []].append(peg)
                }
            }
            for members in courseBuckets.values where members.count == 2 {
                let sorted = members.sorted { $0.point.postY < $1.point.postY }
                let a = sorted[0]
                let b = sorted[1]
                let isLeftSide = a.point.postX < 50
                let bx = w * (isLeftSide ? 0.305 : 0.695)
                let y0 = h * a.point.postY / 100.0
                let y1 = h * b.point.postY / 100.0
                let tick = isLeftSide ? TonusMetrics.woodBracketInset : -TonusMetrics.woodBracketInset
                var br = Path()
                br.move(to: CGPoint(x: bx + tick, y: y0))
                br.addLine(to: CGPoint(x: bx, y: y0))
                br.addLine(to: CGPoint(x: bx, y: y1))
                br.addLine(to: CGPoint(x: bx + tick, y: y1))
                ctx.stroke(
                    br,
                    with: .color(TonusStudioColor.woodBindingCream.opacity(TonusMetrics.headstockBracketOpacity)),
                    style: StrokeStyle(lineWidth: TonusMetrics.woodBracketWidth, lineCap: .round, lineJoin: .round)
                )
            }

            // Draw bone nut
            let nutRect = CGRect(
                x: cx - nutHalfW - TonusMetrics.woodNutOverhang,
                y: nutY - TonusMetrics.woodNutHeight * 0.5,
                width: (nutHalfW + TonusMetrics.woodNutOverhang) * 2,
                height: TonusMetrics.woodNutHeight
            )
            ctx.fill(
                Path(roundedRect: nutRect, cornerRadius: TonusMetrics.spaceXXS),
                with: .linearGradient(
                    Gradient(colors: [TonusStudioColor.nutBoneTop, TonusStudioColor.nutBoneBot]),
                    startPoint: CGPoint(x: TonusMetrics.spaceZero, y: nutRect.minY),
                    endPoint: CGPoint(x: TonusMetrics.spaceZero, y: nutRect.maxY)
                )
            )

            // Strings + brushed chrome tuning posts
            let count = max(1, pegs.count)
            let ordered = pegs.sorted { $0.index < $1.index }
            let postScale: CGFloat = pegs.count >= TonusMetrics.pegDialCustomCompactThreshold ? 0.68 : 1.0
            for (i, peg) in ordered.enumerated() {
                let px = w * peg.point.postX / 100.0
                let py = h * peg.point.postY / 100.0
                let frac = count <= 1 ? 0.5 : CGFloat(i) / CGFloat(count - 1)
                let xNutFinal = (cx - nutHalfW + TonusMetrics.spaceSM) + frac * (nutHalfW * 2 - TonusMetrics.spaceLG)

                let rOuter: CGFloat = TonusMetrics.woodPostOuterR * postScale
                let outer = CGRect(x: px - rOuter, y: py - rOuter, width: rOuter * 2, height: rOuter * 2)
                ctx.fill(
                    Path(ellipseIn: outer),
                    with: .linearGradient(
                        Gradient(colors: [TonusStudioColor.chromeLight, TonusStudioColor.chromeDark]),
                        startPoint: CGPoint(x: px - rOuter, y: py - rOuter),
                        endPoint: CGPoint(x: px + rOuter, y: py + rOuter)
                    )
                )
                let rInner: CGFloat = TonusMetrics.woodPostInnerR * postScale
                let inner = CGRect(x: px - rInner, y: py - rInner, width: rInner * 2, height: rInner * 2)
                ctx.fill(Path(ellipseIn: inner), with: .color(TonusStudioColor.pegBacking))

                let rCap: CGFloat = TonusMetrics.woodPostCapR * postScale
                let cap = CGRect(x: px - rCap, y: py - rCap, width: rCap * 2, height: rCap * 2)
                ctx.fill(
                    Path(ellipseIn: cap),
                    with: .linearGradient(
                        Gradient(colors: [TonusStudioColor.chromeLight, TonusStudioColor.chromeDark]),
                        startPoint: CGPoint(x: px - rCap, y: py - rCap),
                        endPoint: CGPoint(x: px + rCap, y: py + rCap)
                    )
                )

                var sPath = Path()
                if silhouette == .banjo5 && peg.def.side == "left" && peg.def.position == 2 {
                    sPath.move(to: CGPoint(x: cx - nutHalfW + TonusMetrics.spaceXS, y: h))
                    sPath.addLine(to: CGPoint(x: px, y: py))
                } else {
                    sPath.move(to: CGPoint(x: xNutFinal, y: h))
                    sPath.addLine(to: CGPoint(x: xNutFinal, y: nutY))
                    sPath.addLine(to: CGPoint(x: px, y: py))
                }
                let sColor = peg.def.gauge >= 3 ? TonusStudioColor.bronzeString : TonusStudioColor.steelString
                ctx.stroke(
                    sPath,
                    with: .color(sColor.opacity(0.92)),
                    style: StrokeStyle(lineWidth: max(TonusMetrics.headstockStringMinWidth, CGFloat(peg.def.gauge) * TonusMetrics.headstockStringGaugeFactor), lineCap: .round)
                )
            }
        }
        .scaleEffect(x: leftHanded ? -1 : 1, y: 1)
    }
}
