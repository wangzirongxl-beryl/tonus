package com.lixiaolai.tonus.data

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.lixiaolai.tonus.core.TonusCatalog
import com.lixiaolai.tonus.core.TonusTheoryBridge
import com.lixiaolai.tonus.core.TuningFamilyDef
import com.lixiaolai.tonus.core.TuningPresetModel
import com.lixiaolai.tonus.core.TuningStringDef
import com.lixiaolai.tonus.core.TuningsSeedDoc
import java.util.Collections
import java.util.WeakHashMap
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

const val MAX_CUSTOM_STRINGS = TonusCatalog.MAX_CUSTOM_STRINGS
const val MAX_CUSTOM_NAME_LEN = TonusCatalog.MAX_CUSTOM_NAME_LEN
const val MIN_CUSTOM_MIDI = TonusCatalog.MIN_CUSTOM_MIDI
const val MAX_CUSTOM_MIDI = TonusCatalog.MAX_CUSTOM_MIDI
val CUSTOM_INSTRUMENT_IDS = TonusCatalog.CUSTOM_INSTRUMENT_IDS
val CATEGORY_ORDER = TonusCatalog.CATEGORY_ORDER

data class CustomTuningDraft(
    val id: String? = null,
    val name: String = "",
    val instrument: String = "guitar",
    val pairedCourses: Boolean = false,
    val midis: List<Int> = listOf(40, 45, 50, 55, 59, 64),
    val error: String? = null,
)

data class NoteChipItem(val index: Int, val id: String, val text: String, val midi: Int)
data class NoteChipGroup(val isPaired: Boolean, val courseId: Int? = null, val items: List<NoteChipItem>)

internal class TuningCatalogHolder {
    var families by mutableStateOf(TonusCatalog.DEFAULT_FAMILIES)
    var customTunings by mutableStateOf<List<TuningPresetModel>>(emptyList())
}

private val catalogRegistry: MutableMap<TonusStore, TuningCatalogHolder> =
    Collections.synchronizedMap(WeakHashMap())

internal fun TonusStore.catalogHolder(): TuningCatalogHolder =
    catalogRegistry.getOrPut(this) { TuningCatalogHolder() }

val TonusStore.tuningFamilies: List<TuningFamilyDef>
    get() = catalogHolder().families

val TonusStore.customTunings: List<TuningPresetModel>
    get() = catalogHolder().customTunings

fun TonusStore.allCatalogPresets(): List<TuningPresetModel> =
    presets + catalogHolder().customTunings

internal fun TonusStore.loadCatalogSeed(doc: TuningsSeedDoc): List<TuningPresetModel> {
    catalogHolder().families = doc.families.ifEmpty { TonusCatalog.DEFAULT_FAMILIES }
    return doc.presets
}

internal fun TonusStore.restoreCatalogCustomTunings(rawItems: List<JsonObject>) {
    val builtinIds = presets.mapTo(mutableSetOf()) { it.id }
    val seen = mutableSetOf<String>()
    val valid = mutableListOf<TuningPresetModel>()
    for (item in rawItems) {
        if (valid.size >= TonusCatalog.MAX_CUSTOM_TUNINGS) break
        val parsed = TonusCatalog.parsePersistedCustomTuning(item, builtinIds)
        if (parsed != null && seen.add(parsed.id)) valid += parsed
    }
    catalogHolder().customTunings = valid
}

internal fun TonusStore.serializedCustomTunings(): List<JsonObject> =
    catalogHolder().customTunings.map { TonusCatalog.serializeCustomTuning(it) }

fun TonusStore.selectTuningPreset(presetId: String) {
    val target = allCatalogPresets().firstOrNull { it.id == presetId } ?: return
    selectedPresetId = target.id
    selectedStringIndex = 0
    tunedStrings = emptySet()
    if (kernel.isOpen) {
        kernel.dispatch("""{"cmd":"select_preset","preset_id":${JsonPrimitive(target.id)}}""")
    }
    recomputeChords()
    syncEngine()
}

fun TonusStore.saveCustomTuning(draft: CustomTuningDraft): Result<TuningPresetModel> {
    val holder = catalogHolder()
    return TonusCatalog.buildCustomTuning(
        existingId = draft.id,
        rawName = draft.name,
        instrument = draft.instrument,
        pairedCourses = draft.pairedCourses,
        midis = draft.midis,
        builtins = presets,
        existingCustoms = holder.customTunings,
    ).onSuccess { saved ->
        val next = holder.customTunings.toMutableList()
        val idx = next.indexOfFirst { it.id == saved.id }
        if (idx >= 0) next[idx] = saved else next.add(saved)
        holder.customTunings = next
        if (kernel.isOpen) {
            val payload = buildJsonObject {
                put("cmd", "save_custom_tuning")
                put("select", true)
                put("tuning", TonusCatalog.serializeCustomTuning(saved))
            }
            kernel.dispatch(payload.toString())
        }
        selectedPresetId = saved.id
        selectedStringIndex = 0
        tunedStrings = emptySet()
        recomputeChords()
        syncEngine()
    }
}

fun TonusStore.deleteCustomTuning(id: String) {
    val holder = catalogHolder()
    holder.customTunings = holder.customTunings.filterNot { it.id == id }
    if (kernel.isOpen) {
        kernel.dispatch("""{"cmd":"delete_custom_tuning","id":${JsonPrimitive(id)}}""")
    }
    if (selectedPresetId == id) {
        selectedPresetId = presets.firstOrNull { it.id == "guitar-standard" }?.id
            ?: presets.firstOrNull()?.id ?: "guitar-standard"
        selectedStringIndex = 0
        tunedStrings = emptySet()
        recomputeChords()
    }
    syncEngine()
}

fun TonusStore.localizedPresetName(preset: TuningPresetModel): String {
    val fb = preset.name.value(lang).ifEmpty { preset.shortName.ifEmpty { preset.id } }
    if (preset.isCustom == true) return preset.name.en.ifEmpty { fb }
    val key = preset.nameKey ?: "tuningPresets.${preset.id}"
    val dot = key.indexOf('.')
    return if (dot > 0 && dot < key.length - 1) t(key.substring(0, dot), key.substring(dot + 1), fb) else fb
}

fun TonusStore.localizedFamilyName(family: TuningFamilyDef): String {
    val dot = family.nameKey.indexOf('.')
    return if (dot > 0 && dot < family.nameKey.length - 1) {
        t(family.nameKey.substring(0, dot), family.nameKey.substring(dot + 1), family.id)
    } else family.id
}

fun TonusStore.localizedInstrumentName(instId: String): String =
    t("instruments", if (instId == "double_bass") "doubleBass" else instId, instId)

fun TonusStore.localizedVariantName(variant: String): String = t("tuningVariants", variant, variant)
fun TonusStore.localizedCategoryName(category: String): String = t("tuningCategories", category, category)

fun TonusStore.compactPresetBadge(preset: TuningPresetModel): String = when {
    preset.isCustom == true -> t("tuningCategories", "custom", "Custom")
    preset.instrument == "chromatic" -> t("instruments", "chromatic", "Chromatic")
    preset.pairedCourses && preset.strings.size == 12 -> t("tuningVariants", "12-string", "12-String")
    preset.pairedCourses && preset.strings.size == 8 -> t("tuningPicker", "pairedBadge", "Paired")
    preset.id == "ukulele-low-g" -> t("instruments", "ukeLowG", "Low G")
    preset.id == "ukulele-standard" -> t("instruments", "ukeHighG", "High G")
    else -> localizedVariantName(presetVariantOf(preset))
}

fun presetFamilyOf(preset: TuningPresetModel): String = TonusCatalog.familyOf(preset)
fun presetVariantOf(preset: TuningPresetModel): String = TonusCatalog.variantOf(preset)
fun presetCategoryOf(preset: TuningPresetModel): String = TonusCatalog.categoryOf(preset)

fun TonusStore.variantsForFamily(familyId: String): List<String> =
    presets.filter { presetFamilyOf(it) == familyId }.map { presetVariantOf(it) }.distinct()

fun TonusStore.searchCatalogPresets(query: String): List<TuningPresetModel> {
    val q = query.trim().lowercase()
    val all = allCatalogPresets()
    if (q.isEmpty()) return all
    return all.filter { p ->
        localizedPresetName(p).lowercase().contains(q) ||
            p.id.lowercase().contains(q) ||
            p.shortName.lowercase().contains(q) ||
            p.name.en.lowercase().contains(q) ||
            p.name.zh.lowercase().contains(q) ||
            p.instrument.lowercase().contains(q) ||
            presetFamilyOf(p).lowercase().contains(q) ||
            presetVariantOf(p).lowercase().contains(q) ||
            presetCategoryOf(p).lowercase().contains(q) ||
            p.strings.any { s -> "${s.label}${s.octave}".lowercase().contains(q) }
    }
}

fun TonusStore.buildPresetChipGroups(preset: TuningPresetModel): List<NoteChipGroup> {
    val isFlat = preset.accidentalContext == "flats"
    fun makeItem(s: TuningStringDef, idx: Int): NoteChipItem {
        val spelled = TonusTheoryBridge.spellNote(s.midi, accidentalPref, isFlat)
        return NoteChipItem(idx, s.id, "$spelled${Math.floorDiv(s.midi, 12) - 1}", s.midi)
    }
    if (preset.pairedCourses && preset.strings.size >= 6 && preset.strings.size % 2 == 0) {
        return (0 until preset.strings.size step 2).map { i ->
            val a = preset.strings[i]
            NoteChipGroup(
                isPaired = true,
                courseId = a.courseId ?: ((preset.strings.size / 2) - (i / 2)),
                items = listOf(makeItem(a, i), makeItem(preset.strings[i + 1], i + 1)),
            )
        }
    }
    return preset.strings.mapIndexed { idx, s -> NoteChipGroup(isPaired = false, items = listOf(makeItem(s, idx))) }
}

fun blankDraftForInstrument(instrument: String = "guitar"): CustomTuningDraft =
    CustomTuningDraft(instrument = instrument, midis = TonusCatalog.defaultMidisFor(instrument))

fun TonusStore.duplicatePresetToDraft(source: TuningPresetModel): CustomTuningDraft {
    val base = localizedPresetName(source)
    val inst = if (source.instrument in TonusCatalog.CUSTOM_INSTRUMENT_IDS) source.instrument else "guitar"
    val midis = source.strings.map { it.midi }.ifEmpty { TonusCatalog.defaultMidisFor(inst) }
    return CustomTuningDraft(
        id = null,
        name = "$base (Custom)".take(MAX_CUSTOM_NAME_LEN),
        instrument = inst,
        pairedCourses = source.pairedCourses && (midis.size == 6 || midis.size == 8 || midis.size == 12),
        midis = midis,
    )
}
