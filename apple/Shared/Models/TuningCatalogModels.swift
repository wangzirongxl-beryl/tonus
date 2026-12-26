import Foundation
import TonusCore

/// Pure catalog, grouping, search, course-pairing, and custom-draft logic kept outside
/// `TonusStore.swift` to honor `spina.ratchet.json` (`<= 693` LOC).
public enum TuningCatalogHelper {
    public static let canonicalFamilies: [TuningFamilyDef] = [
        TuningFamilyDef(id: "guitar", nameKey: "instruments.guitar", icon: "guitar", sortOrder: 0),
        TuningFamilyDef(id: "bass", nameKey: "instruments.bass", icon: "bass", sortOrder: 1),
        TuningFamilyDef(id: "ukulele", nameKey: "instruments.ukulele", icon: "ukulele", sortOrder: 2),
        TuningFamilyDef(id: "violin-family", nameKey: "instruments.violinFamily", icon: "violin", sortOrder: 3),
        TuningFamilyDef(id: "banjo", nameKey: "instruments.banjo", icon: "banjo", sortOrder: 4),
        TuningFamilyDef(id: "mandolin", nameKey: "instruments.mandolin", icon: "mandolin", sortOrder: 5),
        TuningFamilyDef(id: "cavaquinho", nameKey: "instruments.cavaquinho", icon: "cavaquinho", sortOrder: 6),
        TuningFamilyDef(id: "balalaika", nameKey: "instruments.balalaika", icon: "balalaika", sortOrder: 7),
        TuningFamilyDef(id: "custom", nameKey: "instruments.custom", icon: "sliders", sortOrder: 8),
        TuningFamilyDef(id: "chromatic", nameKey: "instruments.chromatic", icon: "chromatic", sortOrder: 9),
    ]

    public static let editableInstruments: [String] = [
        "guitar", "bass", "ukulele", "violin", "viola", "cello",
        "double_bass", "banjo", "mandolin", "cavaquinho", "balalaika",
    ]

    public static let categoryOrder: [String] = ["standard", "power", "open", "extras", "custom"]

    private static let variantOrderByFamily: [String: [String]] = [
        "guitar": ["6-string", "7-string", "8-string", "12-string"],
        "bass": ["4-string", "5-string", "6-string"],
        "violin-family": ["violin", "viola", "cello", "double-bass"],
        "banjo": ["5-string", "4-string"],
        "mandolin": ["4-course", "8-string"],
    ]

    public static func familyIcon(for familyId: String) -> String {
        switch familyId {
        case "guitar": "guitars"
        case "bass": "guitars.fill"
        case "ukulele": "music.note"
        case "violin-family": "waveform.path.ecg"
        case "banjo": "circle.grid.cross"
        case "mandolin": "music.quarternote.3"
        case "cavaquinho": "music.note.list"
        case "balalaika": "triangle"
        case "custom": "slider.horizontal.3"
        case "chromatic": "tuningfork"
        default: "guitars"
        }
    }

    public static func familyLocalizationKey(for familyId: String) -> (key: String, fallback: String) {
        switch familyId {
        case "guitar": ("guitar", "Guitar")
        case "bass": ("bass", "Bass")
        case "ukulele": ("ukulele", "Ukulele")
        case "violin-family": ("violinFamily", "Violin family")
        case "banjo": ("banjo", "Banjo")
        case "mandolin": ("mandolin", "Mandolin")
        case "cavaquinho": ("cavaquinho", "Cavaquinho")
        case "balalaika": ("balalaika", "Balalaika")
        case "custom": ("custom", "Custom tuning")
        case "chromatic": ("chromatic", "Chromatic")
        default: (familyId, familyId.capitalized)
        }
    }

    public static func instrumentLocalizationKey(for instrumentId: String) -> (key: String, fallback: String) {
        switch instrumentId {
        case "guitar": ("guitar", "Guitar")
        case "bass": ("bass", "Bass")
        case "ukulele": ("ukulele", "Ukulele")
        case "violin": ("violin", "Violin")
        case "viola": ("viola", "Viola")
        case "cello": ("cello", "Cello")
        case "double_bass": ("doubleBass", "Double Bass")
        case "banjo": ("banjo", "Banjo")
        case "mandolin": ("mandolin", "Mandolin")
        case "cavaquinho": ("cavaquinho", "Cavaquinho")
        case "balalaika": ("balalaika", "Balalaika")
        case "chromatic": ("chromatic", "Chromatic")
        default: (instrumentId, instrumentId.replacingOccurrences(of: "_", with: " ").capitalized)
        }
    }

    public static func variantFallback(for variant: String) -> String {
        switch variant {
        case "3-string": "3-String"
        case "4-string": "4-String"
        case "5-string": "5-String"
        case "6-string": "6-String"
        case "7-string": "7-String"
        case "8-string": "8-String"
        case "12-string": "12-String"
        case "4-course": "4-Course"
        case "violin": "Violin"
        case "viola": "Viola"
        case "cello": "Cello"
        case "double-bass": "Double Bass"
        case "chromatic": "Chromatic"
        default: variant.replacingOccurrences(of: "-", with: " ").capitalized
        }
    }

    public static func categoryFallback(for category: String) -> String {
        switch category {
        case "standard": "Standard"
        case "power": "Power"
        case "open": "Open"
        case "extras": "Extras"
        case "custom": "Custom"
        default: category.capitalized
        }
    }

    public static func variants(for familyId: String, presets: [TuningPresetModel]) -> [String] {
        let present = Set(presets.filter { $0.resolvedFamily == familyId && !$0.variant.isEmpty }.map(\.variant))
        guard present.count > 1 else { return Array(present) }
        if let preferred = variantOrderByFamily[familyId] {
            let ordered = preferred.filter { present.contains($0) }
            let extra = present.subtracting(ordered).sorted()
            return ordered + extra
        }
        return present.sorted()
    }

    public static func presets(
        in familyId: String,
        variant: String?,
        builtin: [TuningPresetModel],
        custom: [TuningPresetModel]
    ) -> [TuningPresetModel] {
        if familyId == "custom" {
            return custom
        }
        return builtin.filter { p in
            guard p.resolvedFamily == familyId else { return false }
            if let variant, !variant.isEmpty {
                return p.variant == variant
            }
            return true
        }
    }

    public static func groupedByCategory(_ presets: [TuningPresetModel]) -> [(category: String, presets: [TuningPresetModel])] {
        var buckets: [String: [TuningPresetModel]] = [:]
        for p in presets {
            buckets[p.resolvedCategory, default: []].append(p)
        }
        var out: [(String, [TuningPresetModel])] = []
        for cat in categoryOrder {
            if let list = buckets.removeValue(forKey: cat), !list.isEmpty {
                out.append((cat, list))
            }
        }
        for cat in buckets.keys.sorted() {
            if let list = buckets[cat], !list.isEmpty {
                out.append((cat, list))
            }
        }
        return out
    }

    public static func count(in familyId: String, builtin: [TuningPresetModel], custom: [TuningPresetModel]) -> Int {
        if familyId == "custom" { return custom.count }
        return builtin.filter { $0.resolvedFamily == familyId }.count
    }

    public static func search(
        query: String,
        builtin: [TuningPresetModel],
        custom: [TuningPresetModel],
        localizePreset: (TuningPresetModel) -> String = { $0.name.en }
    ) -> [TuningPresetModel] {
        let q = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        let all = builtin + custom
        guard !q.isEmpty else { return all }
        let qCompact = q.replacingOccurrences(of: "-", with: "").replacingOccurrences(of: " ", with: "")
        return all.filter { p in
            let loc = localizePreset(p).lowercased()
            let fields = [
                p.id, p.shortName, p.name.en, p.name.zh, p.name.ja, p.name.es,
                loc, p.instrument, p.resolvedFamily, p.variant, p.resolvedCategory,
            ]
            if fields.contains(where: {
                let low = $0.lowercased()
                return low.contains(q) || (!qCompact.isEmpty && low.replacingOccurrences(of: "-", with: "").replacingOccurrences(of: " ", with: "").contains(qCompact))
            }) {
                return true
            }
            return p.strings.contains { s in
                let token = s.noteOctaveText.lowercased()
                return token == q || token.contains(q)
            }
        }
    }

    /// Groups adjacent strings sharing a `courseId` into paired course chunks (preserving physical order).
    public static func groupedCourses(for strings: [TuningStringDef]) -> [[(index: Int, string: TuningStringDef)]] {
        var result: [[(index: Int, string: TuningStringDef)]] = []
        var idx = 0
        while idx < strings.count {
            let cur = strings[idx]
            if let cid = cur.courseId,
               idx + 1 < strings.count,
               strings[idx + 1].courseId == cid {
                result.append([(idx, cur), (idx + 1, strings[idx + 1])])
                idx += 2
            } else {
                result.append([(idx, cur)])
                idx += 1
            }
        }
        return result
    }

    public static func compactBadge(for preset: TuningPresetModel) -> String? {
        if preset.isCustomPreset { return "Custom" }
        if preset.id == "chromatic" { return nil }
        switch preset.variant {
        case "12-string": return "12-Str"
        case "8-string": return "8-Str"
        case "7-string": return "7-Str"
        case "5-string": return "5-Str"
        case "6-string": return preset.instrument == "bass" ? "6-Str" : nil
        default: break
        }
        if preset.id == "ukulele-low-g" { return "Low G" }
        if preset.id == "ukulele-baritone" { return "Baritone" }
        if preset.pairedCourses { return "Paired" }
        return nil
    }

    public static func defaultMidis(forInstrument instrument: String, count: Int) -> [Int32] {
        let base: [Int32] = switch instrument {
        case "bass": count == 5 ? [23, 28, 33, 38, 43] : (count == 6 ? [23, 28, 33, 38, 43, 48] : [28, 33, 38, 43])
        case "ukulele": [67, 60, 64, 69]
        case "violin", "mandolin": count == 8 ? [55, 55, 62, 62, 69, 69, 76, 76] : [55, 62, 69, 76]
        case "viola": [48, 55, 62, 69]
        case "cello": [36, 43, 50, 57]
        case "double_bass": count == 5 ? [23, 28, 33, 38, 43] : [28, 33, 38, 43]
        case "banjo": count == 4 ? [48, 55, 62, 69] : [67, 50, 55, 59, 62]
        case "cavaquinho": [62, 67, 71, 74]
        case "balalaika": [64, 64, 69]
        default:
            switch count {
            case 7: [35, 40, 45, 50, 55, 59, 64]
            case 8: [30, 35, 40, 45, 50, 55, 59, 64]
            case 12: [52, 40, 57, 45, 62, 50, 67, 55, 59, 59, 64, 64]
            default: [40, 45, 50, 55, 59, 64]
            }
        }
        return resizedMidis(base, to: count)
    }

    public static func resizedMidis(_ existing: [Int32], to targetCount: Int) -> [Int32] {
        let clamped = max(TonusMetrics.customMinStrings, min(TonusMetrics.customMaxStrings, targetCount))
        var out = Array(existing.prefix(clamped))
        while out.count < clamped {
            let next = min(Int32(TonusMetrics.customMaxMidi), (out.last ?? 40) + 5)
            out.append(next)
        }
        return out
    }

    public static func supportsPairedCourses(stringCount: Int) -> Bool {
        stringCount == 6 || stringCount == 8 || stringCount == 12
    }

    public static func noteDisplay(midi: Int32, accidentalPref: TonusAccidentalKind = .sharps, isFlat: Bool = false) -> String {
        let clamped = max(Int32(TonusMetrics.customMinMidi), min(Int32(TonusMetrics.customMaxMidi), midi))
        let name = TonusTheoryAPI.spellNote(midi: clamped, keySignatureFifths: 0, accidentalPref: accidentalPref, tuningIsFlat: isFlat)
        let octave = Int(clamped / 12) - 1
        return "\(name)\(octave)"
    }
}

/// Editable draft used by `CustomTuningEditorView`.
public struct CustomTuningDraft: Sendable, Equatable {
    public var id: String?
    public var name: String
    public var instrument: String
    public var midis: [Int32]
    public var pairedCourses: Bool
    public var accidentalContext: String

    public init(
        id: String? = nil,
        name: String = "",
        instrument: String = "guitar",
        midis: [Int32] = [40, 45, 50, 55, 59, 64],
        pairedCourses: Bool = false,
        accidentalContext: String = "sharps"
    ) {
        self.id = id
        self.name = name
        self.instrument = instrument
        self.midis = midis
        self.pairedCourses = pairedCourses
        self.accidentalContext = accidentalContext
    }

    public static func fromPreset(_ preset: TuningPresetModel, keepId: Bool) -> CustomTuningDraft {
        CustomTuningDraft(
            id: keepId ? preset.id : nil,
            name: keepId ? preset.name.en : "\(preset.name.en) (Custom)".prefix(TonusMetrics.customNameMaxLength).description,
            instrument: preset.instrument == "chromatic" ? "guitar" : preset.instrument,
            midis: preset.strings.isEmpty ? [40, 45, 50, 55, 59, 64] : preset.strings.map(\.midi),
            pairedCourses: preset.pairedCourses,
            accidentalContext: preset.accidentalContext
        )
    }

    public var isEditingExisting: Bool {
        id != nil
    }
}

private struct TuningCatalogQueryResponse: Decodable {
    let value: ValuePayload?
    struct ValuePayload: Decodable {
        let families: [TuningFamilyDef]?
        let customTunings: [TuningPresetModel]?
        enum CodingKeys: String, CodingKey {
            case families
            case customTunings = "custom_tunings"
        }
    }
}

private struct CustomTuningMutationResponse: Decodable {
    let ok: Bool
    let error: String?
    let value: ValuePayload?
    struct ValuePayload: Decodable {
        let tuning: TuningPresetModel?
    }
}

public extension TonusStore {
    static func loadCustomTunings(from kernel: TonusKernelClient) -> [TuningPresetModel] {
        let res = kernel.dispatch("query_tuning_catalog")
        guard res.ok,
              let decoded = try? JSONDecoder().decode(TuningCatalogQueryResponse.self, from: res.rawJSON) else {
            return []
        }
        return decoded.value?.customTunings ?? []
    }

    var builtinPresets: [TuningPresetModel] {
        presets.filter { !$0.isCustomPreset }
    }

    var customTunings: [TuningPresetModel] {
        presets.filter(\.isCustomPreset)
    }

    var tuningFamilies: [TuningFamilyDef] {
        let bundled = TuningsSeedFile.loadBundledCatalog().families
        return bundled.isEmpty ? TuningCatalogHelper.canonicalFamilies : bundled.sorted { $0.sortOrder < $1.sortOrder }
    }

    func localizedFamilyName(_ familyId: String) -> String {
        let pair = TuningCatalogHelper.familyLocalizationKey(for: familyId)
        return t("instruments", pair.key, fallback: pair.fallback)
    }

    func localizedInstrumentName(_ instrumentId: String) -> String {
        let pair = TuningCatalogHelper.instrumentLocalizationKey(for: instrumentId)
        return t("instruments", pair.key, fallback: pair.fallback)
    }

    func localizedVariantName(_ variant: String) -> String {
        t("tuningVariants", variant, fallback: TuningCatalogHelper.variantFallback(for: variant))
    }

    func localizedCategoryName(_ category: String) -> String {
        t("tuningCategories", category, fallback: TuningCatalogHelper.categoryFallback(for: category))
    }

    func localizedPresetName(_ preset: TuningPresetModel) -> String {
        if preset.isCustomPreset {
            return preset.name.en
        }
        return t("tuningPresets", preset.id, fallback: preset.name.value(for: lang))
    }

    func syncCustomTuningsFromKernel() {
        let customs = Self.loadCustomTunings(from: kernel)
        presets = builtinPresets + customs
    }

    @discardableResult
    func saveCustomTuning(
        id: String? = nil,
        name: String,
        instrument: String,
        midis: [Int32],
        pairedCourses: Bool,
        accidentalContext: String = "sharps",
        select: Bool = true
    ) -> (preset: TuningPresetModel?, error: String?) {
        if let err = kernel.persistedLoadError {
            return (nil, err)
        }
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            return (nil, t("customTuning", "nameRequired", fallback: "Enter a tuning name."))
        }
        var payload: [String: Any] = [
            "name": String(trimmed.prefix(TonusMetrics.customNameMaxLength)),
            "instrument": instrument,
            "midis": midis.map { Int($0) },
            "paired_courses": pairedCourses && TuningCatalogHelper.supportsPairedCourses(stringCount: midis.count),
            "accidental_context": accidentalContext,
            "select": false,
            "now_unix_s": Int64(Date().timeIntervalSince1970),
        ]
        if let id, !id.isEmpty {
            payload["id"] = id
        }
        let res = kernel.dispatch("save_custom_tuning", payload)
        let decoded = try? JSONDecoder().decode(CustomTuningMutationResponse.self, from: res.rawJSON)
        guard res.ok, let saved = decoded?.value?.tuning else {
            return (nil, decoded?.error ?? res.error ?? "Failed to save custom tuning")
        }
        syncCustomTuningsFromKernel()
        drainEffects()
        if select {
            selectPreset(saved)
        } else if selectedPresetId == saved.id {
            syncEngine()
        } else {
            saveState()
        }
        return (saved, nil)
    }

    @discardableResult
    func deleteCustomTuning(id: String) -> Bool {
        if kernel.persistedLoadError != nil { return false }
        let wasActive = selectedPresetId == id
        let res = kernel.dispatch("delete_custom_tuning", ["id": id])
        guard res.ok else { return false }
        syncCustomTuningsFromKernel()
        drainEffects()
        if wasActive, let fallback = builtinPresets.first(where: { $0.id == Self.defaultPresetId }) ?? builtinPresets.first {
            selectPreset(fallback)
        } else {
            saveState()
        }
        return true
    }

    @discardableResult
    func duplicatePresetToCustom(
        presetId: String,
        name: String? = nil,
        select: Bool = false
    ) -> (preset: TuningPresetModel?, error: String?) {
        if let err = kernel.persistedLoadError {
            return (nil, err)
        }
        var payload: [String: Any] = [
            "preset_id": presetId,
            "select": false,
            "now_unix_s": Int64(Date().timeIntervalSince1970),
        ]
        if let name = name?.trimmingCharacters(in: .whitespacesAndNewlines), !name.isEmpty {
            payload["name"] = String(name.prefix(TonusMetrics.customNameMaxLength))
        }
        let res = kernel.dispatch("duplicate_preset_to_custom", payload)
        let decoded = try? JSONDecoder().decode(CustomTuningMutationResponse.self, from: res.rawJSON)
        guard res.ok, let created = decoded?.value?.tuning else {
            return (nil, decoded?.error ?? res.error ?? "Failed to duplicate tuning")
        }
        syncCustomTuningsFromKernel()
        drainEffects()
        if select {
            selectPreset(created)
        } else {
            saveState()
        }
        return (created, nil)
    }
}
