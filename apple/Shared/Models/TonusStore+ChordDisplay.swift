import Foundation
import TonusCore

extension TonusStore {
    public var useFlatsForDisplay: Bool { accidentalPref == .flats || (accidentalPref == .auto && (currentPreset?.isFlatTuning ?? false)) }
    public var selectedLibraryVoicing: TonusLibraryChordInfo? { activeChordVoicings.isEmpty ? nil : activeChordVoicings[min(max(0, chordVoicingIndex), activeChordVoicings.count - 1)] }
    public var selectedCapoHeroVoicing: TonusLibraryChordInfo? {
        guard capoFret > 0, let id = selectedCapoVoicingId, let r = solvedVoicings.first(where: { $0.id == id }) else { return nil }
        return TonusChordText.capoSynthVoicing(from: r, instrument: chordInstrument, rootPC: chordRootPC, quality: chordQuality, capoFret: capoFret, openMidis: activeCapoSolverOpenMidis)
    }
    public var activeHeroVoicing: TonusLibraryChordInfo? { selectedCapoHeroVoicing ?? selectedLibraryVoicing }
    public var activeLibPattern: TonusPatternDef? { libPatterns.isEmpty ? nil : libPatterns[min(max(0, selectedPatternIndex), libPatterns.count - 1)] }
    public var activeCapoSolverOpenMidis: [Int32] {
        guard let p = currentPreset, (chordInstrument.isUkulele ? p.id == chordInstrument.presetId : (p.instrument == "guitar" && !p.pairedCourses)), p.stringCount == chordInstrument.openMidis.count else { return chordInstrument.openMidis }
        let m = p.strings.map(\.midi).filter { $0 > 0 }; return m.count == chordInstrument.openMidis.count ? m : chordInstrument.openMidis
    }
    public var capoSolverTuningLabel: String? {
        guard let p = currentPreset, (chordInstrument.isUkulele ? p.id == chordInstrument.presetId : (p.instrument == "guitar" && !p.pairedCourses)), p.stringCount == chordInstrument.openMidis.count, p.id != chordInstrument.presetId else { return nil }; return p.shortName
    }
    public func practiceChordDisplayLabel(rootPC: UInt8, quality: UInt8, bassPC: Int8, capoFret: UInt8, flats: Bool) -> String {
        TonusChordText.practiceChordLabel(rootPC: rootPC, quality: quality, bassPC: bassPC, capoFret: capoFret, flats: flats, format: t("practice", "capoSoundingFormat", fallback: "%@ · Capo %d (%@)"))
    }

    public func trainerSlotDisplays() -> [TrainerSlotDisplay] {
        TonusChordText.buildTrainerSlots(mode: trainerMode, useProgressionLoop: useProgressionLoop, practiceCapoVoicing: selectedPracticeCapoVoicing, selectedLibraryVoicing: selectedLibraryVoicing, instrument: chordInstrument, rootPC: chordRootPC, quality: chordQuality, customSlots: trainerCustomSlots, progressions: progressions, selectedProgressionId: selectedProgressionId, trainerKeyPC: trainerKeyPC, flats: useFlatsForDisplay)
    }

    func demoDisplayIndex(count: Int) -> Int {
        guard count > 0 else { return 0 }
        if !trainerPlaying || demoPaused, let index = demoPreviewSlot, (0..<count).contains(index) {
            return index
        }
        return trainerPlaying ? trainerFrame.activeChordSlot % count : 0
    }

    func previewDemoChord(at index: Int) {
        guard trainerMode == .demo, useProgressionLoop, trainerSlotDisplays().indices.contains(index) else { return }
        if trainerPlaying && !demoPaused {
            toggleDemoPause()
            guard demoPaused else { return }
        }
        demoPreviewSlot = index
    }
}
