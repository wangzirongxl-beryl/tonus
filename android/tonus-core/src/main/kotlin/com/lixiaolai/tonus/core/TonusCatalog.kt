package com.lixiaolai.tonus.core

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put

object TonusCatalog {
    const val MAX_CUSTOM_TUNINGS = 64
    const val MAX_CUSTOM_STRINGS = 12
    const val MAX_CUSTOM_NAME_LEN = 80
    const val MIN_CUSTOM_MIDI = 12
    const val MAX_CUSTOM_MIDI = 108

    val CUSTOM_INSTRUMENT_IDS = listOf(
        "guitar", "bass", "ukulele", "violin", "viola", "cello",
        "double_bass", "banjo", "mandolin", "cavaquinho", "balalaika",
    )

    val DEFAULT_FAMILIES = listOf(
        TuningFamilyDef("guitar", "instruments.guitar", "guitar", 0),
        TuningFamilyDef("bass", "instruments.bass", "bass", 1),
        TuningFamilyDef("ukulele", "instruments.ukulele", "ukulele", 2),
        TuningFamilyDef("violin-family", "instruments.violinFamily", "violin", 3),
        TuningFamilyDef("banjo", "instruments.banjo", "banjo", 4),
        TuningFamilyDef("mandolin", "instruments.mandolin", "mandolin", 5),
        TuningFamilyDef("cavaquinho", "instruments.cavaquinho", "cavaquinho", 6),
        TuningFamilyDef("balalaika", "instruments.balalaika", "balalaika", 7),
        TuningFamilyDef("custom", "instruments.custom", "sliders", 8),
        TuningFamilyDef("chromatic", "instruments.chromatic", "chromatic", 9),
    )

    val CATEGORY_ORDER = listOf("standard", "power", "open", "extras", "custom")

    private val SHARPS = arrayOf("C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B")

    fun familyOf(preset: TuningPresetModel): String {
        if (preset.isCustom == true) return "custom"
        if (preset.family.isNotEmpty()) return preset.family
        return when (preset.instrument) {
            "violin", "viola", "cello", "double_bass" -> "violin-family"
            else -> preset.instrument.ifEmpty { "guitar" }
        }
    }

    fun variantOf(preset: TuningPresetModel): String {
        if (preset.variant.isNotEmpty()) return preset.variant
        if (preset.instrument == "chromatic") return "chromatic"
        val n = preset.strings.size.takeIf { it > 0 } ?: preset.stringCount.takeIf { it > 0 } ?: 6
        return "$n-string"
    }

    fun categoryOf(preset: TuningPresetModel): String {
        if (preset.isCustom == true) return "custom"
        return preset.category.ifEmpty { "standard" }
    }

    fun defaultDspProfileFor(instrument: String): String = when (instrument) {
        "guitar", "viola", "cello" -> "guitar"
        "bass", "double_bass" -> "bass"
        "chromatic" -> "chromatic"
        else -> "ukulele"
    }

    fun defaultHeadstockFor(instrument: String, stringCount: Int, pairedCourses: Boolean): String = when {
        pairedCourses && stringCount == 12 -> "6x6"
        pairedCourses && stringCount == 8 -> "4x4"
        instrument == "guitar" && stringCount == 6 && !pairedCourses -> "3x3"
        instrument == "guitar" && (stringCount == 7 || stringCount == 8) && !pairedCourses -> "6inline"
        instrument == "bass" && stringCount == 4 && !pairedCourses -> "4inline"
        instrument == "bass" && stringCount == 5 && !pairedCourses -> "5inline"
        instrument == "bass" && stringCount == 6 && !pairedCourses -> "3x3"
        instrument == "double_bass" && stringCount == 5 && !pairedCourses -> "3x2"
        instrument == "banjo" && stringCount == 5 && !pairedCourses -> "4x1"
        instrument == "balalaika" && stringCount == 3 -> "2x1"
        instrument in setOf("ukulele", "violin", "viola", "cello", "double_bass", "banjo", "mandolin", "cavaquinho") &&
            stringCount == 4 && !pairedCourses -> "2x2"
        else -> "custom"
    }

    fun defaultMidisFor(instrument: String = "guitar"): List<Int> = when (instrument) {
        "bass" -> listOf(28, 33, 38, 43)
        "ukulele" -> listOf(67, 60, 64, 69)
        "violin" -> listOf(55, 62, 69, 76)
        "viola" -> listOf(48, 55, 62, 69)
        "cello" -> listOf(36, 43, 50, 57)
        "double_bass" -> listOf(28, 33, 38, 43)
        "banjo" -> listOf(67, 50, 55, 59, 62)
        "mandolin" -> listOf(55, 62, 69, 76)
        "cavaquinho" -> listOf(62, 67, 71, 74)
        "balalaika" -> listOf(64, 64, 69)
        else -> listOf(40, 45, 50, 55, 59, 64)
    }

    private fun slugify(raw: String): String {
        val cleaned = raw.trim().lowercase().replace(Regex("[^a-z0-9]+"), "-").trim('-')
        return (cleaned.ifEmpty { "tuning" }).take(36)
    }

    private fun nextCustomId(name: String, builtins: List<TuningPresetModel>, customs: List<TuningPresetModel>): String {
        val taken = (builtins.map { it.id } + customs.map { it.id }).toSet()
        val base = "custom-${slugify(name)}"
        if (base !in taken) return base
        var n = 2
        while ("$base-$n" in taken) n += 1
        return "$base-$n"
    }

    private fun defaultSideAndPos(idx: Int, total: Int, headstock: String): Pair<String, Int> = when {
        headstock == "4inline" || headstock == "5inline" -> "left" to idx
        headstock == "2x1" && total == 3 -> if (idx < 2) "left" to idx else "right" to 0
        headstock == "4x1" && total == 5 -> when (idx) {
            0 -> "left" to 2
            1 -> "left" to 0
            2 -> "left" to 1
            3 -> "right" to 1
            else -> "right" to 0
        }
        else -> {
            val leftN = (total + 1) / 2
            if (idx < leftN) "left" to idx
            else {
                val rightN = total - leftN
                "right" to (rightN - 1 - (idx - leftN)).coerceAtLeast(0)
            }
        }
    }

    fun buildCustomTuning(
        existingId: String?,
        rawName: String,
        instrument: String,
        pairedCourses: Boolean,
        midis: List<Int>,
        builtins: List<TuningPresetModel>,
        existingCustoms: List<TuningPresetModel>,
        nowUnixS: Long = System.currentTimeMillis() / 1000L,
    ): Result<TuningPresetModel> {
        val name = rawName.trim()
        if (name.isEmpty() || name.length > MAX_CUSTOM_NAME_LEN) {
            return Result.failure(IllegalArgumentException("Name must be 1–$MAX_CUSTOM_NAME_LEN characters."))
        }
        if (instrument !in CUSTOM_INSTRUMENT_IDS) {
            return Result.failure(IllegalArgumentException("Unsupported instrument '$instrument'."))
        }
        val count = midis.size
        if (count !in 1..MAX_CUSTOM_STRINGS) {
            return Result.failure(IllegalArgumentException("String count must be 1–$MAX_CUSTOM_STRINGS."))
        }
        val matchedExisting = existingId?.let { eid -> existingCustoms.firstOrNull { it.id == eid } }
        if (matchedExisting == null && existingCustoms.size >= MAX_CUSTOM_TUNINGS) {
            return Result.failure(IllegalArgumentException("Maximum of $MAX_CUSTOM_TUNINGS custom tunings reached."))
        }
        val id = matchedExisting?.id ?: nextCustomId(name, builtins, existingCustoms)
        val paired = pairedCourses && (count == 6 || count == 8 || count == 12)
        val headstock = defaultHeadstockFor(instrument, count, paired)
        val dsp = defaultDspProfileFor(instrument)

        val strings = mutableListOf<TuningStringDef>()
        for (i in 0 until count) {
            val midi = midis[i]
            if (midi !in MIN_CUSTOM_MIDI..MAX_CUSTOM_MIDI) {
                return Result.failure(IllegalArgumentException("String ${i + 1} MIDI out of $MIN_CUSTOM_MIDI..$MAX_CUSTOM_MIDI range."))
            }
            val label = SHARPS[Math.floorMod(midi, 12)]
            val oct = Math.floorDiv(midi, 12) - 1
            val (side, pos) = defaultSideAndPos(i, count, headstock)
            val courseId = if (paired) (count / 2) - (i / 2) else null
            val partnerMidi = if (paired) midis.getOrNull(if (i % 2 == 0) i + 1 else i - 1) else null
            val courseRole = if (paired) {
                when {
                    partnerMidi == midi -> "unison"
                    partnerMidi != null && midi - partnerMidi == 12 -> "octave"
                    else -> "primary"
                }
            } else null
            strings += TuningStringDef(
                id = "s${i + 1}-$label$oct",
                label = label,
                octave = oct,
                midi = midi,
                side = side,
                position = pos,
                gauge = (count - i).coerceIn(1, 8),
                stringNumber = count - i,
                courseId = courseId,
                courseRole = courseRole,
            )
        }

        return Result.success(
            TuningPresetModel(
                id = id,
                instrument = instrument,
                family = "custom",
                variant = "$count-string",
                category = "custom",
                dspProfile = dsp,
                stringCount = count,
                pairedCourses = paired,
                accidentalContext = "sharps",
                headstockType = headstock,
                name = LocalizedText(zh = name, en = name, ja = name, es = name),
                shortName = name.take(16),
                strings = strings,
                isCustom = true,
                createdAtUnixS = matchedExisting?.createdAtUnixS ?: nowUnixS,
                updatedAtUnixS = nowUnixS,
            )
        )
    }

    fun parsePersistedCustomTuning(obj: JsonObject, builtinIds: Set<String>): TuningPresetModel? {
        val id = (obj["id"] as? JsonPrimitive)?.contentOrNull?.trim() ?: return null
        if (id.isEmpty() || id.length > 64 || id in builtinIds || !id.matches(Regex("^[A-Za-z0-9_-]+$"))) return null
        val rawName = obj["name"]
        val name = when (rawName) {
            is JsonPrimitive -> rawName.contentOrNull?.trim()
            is JsonObject -> (rawName["en"] as? JsonPrimitive)?.contentOrNull?.trim()
            else -> null
        } ?: return null
        if (name.isEmpty() || name.length > MAX_CUSTOM_NAME_LEN) return null
        val inst = (obj["instrument"] as? JsonPrimitive)?.contentOrNull ?: return null
        if (inst !in CUSTOM_INSTRUMENT_IDS) return null
        val rawStrings = obj["strings"] as? JsonArray ?: return null
        if (rawStrings.isEmpty() || rawStrings.size > MAX_CUSTOM_STRINGS) return null

        val seenIds = mutableSetOf<String>()
        val strings = mutableListOf<TuningStringDef>()
        rawStrings.forEachIndexed { idx, el ->
            val sObj = runCatching { el.jsonObject }.getOrNull() ?: return null
            val midi = (sObj["midi"] as? JsonPrimitive)?.intOrNull ?: return null
            if (midi !in MIN_CUSTOM_MIDI..MAX_CUSTOM_MIDI) return null
            val sid = (sObj["id"] as? JsonPrimitive)?.contentOrNull?.trim()?.takeIf { it.isNotEmpty() } ?: "s${idx + 1}"
            if (!seenIds.add(sid)) return null
            val label = (sObj["label"] as? JsonPrimitive)?.contentOrNull?.takeIf { it.isNotEmpty() }
                ?: SHARPS[Math.floorMod(midi, 12)]
            val oct = (sObj["octave"] as? JsonPrimitive)?.intOrNull ?: (Math.floorDiv(midi, 12) - 1)
            val side = if ((sObj["side"] as? JsonPrimitive)?.contentOrNull == "right") "right" else "left"
            val pos = (sObj["position"] as? JsonPrimitive)?.intOrNull ?: idx
            val gauge = ((sObj["gauge"] as? JsonPrimitive)?.intOrNull ?: (rawStrings.size - idx)).coerceIn(1, 8)
            val strNum = ((sObj["string_number"] as? JsonPrimitive)?.intOrNull ?: (rawStrings.size - idx)).coerceIn(1, 12)
            val courseId = (sObj["course_id"] as? JsonPrimitive)?.intOrNull
            val courseRole = (sObj["course_role"] as? JsonPrimitive)?.contentOrNull
            strings += TuningStringDef(sid, label, oct, midi, side, pos, gauge, strNum, courseId, courseRole)
        }

        val paired = (obj["paired_courses"] as? JsonPrimitive)?.booleanOrNull ?: strings.any { it.courseId != null }
        val hs = (obj["headstock_type"] as? JsonPrimitive)?.contentOrNull?.takeIf { it != "none" }
            ?: defaultHeadstockFor(inst, strings.size, paired)
        val dsp = (obj["dsp_profile"] as? JsonPrimitive)?.contentOrNull ?: defaultDspProfileFor(inst)

        return TuningPresetModel(
            id = id,
            instrument = inst,
            family = "custom",
            variant = "${strings.size}-string",
            category = "custom",
            dspProfile = dsp,
            stringCount = strings.size,
            pairedCourses = paired,
            accidentalContext = (obj["accidental_context"] as? JsonPrimitive)?.contentOrNull ?: "sharps",
            headstockType = hs,
            name = LocalizedText(zh = name, en = name, ja = name, es = name),
            shortName = name.take(16),
            strings = strings,
            isCustom = true,
            createdAtUnixS = (obj["created_at_unix_s"] as? JsonPrimitive)?.longOrNull,
            updatedAtUnixS = (obj["updated_at_unix_s"] as? JsonPrimitive)?.longOrNull,
        )
    }

    fun serializeCustomTuning(preset: TuningPresetModel): JsonObject = buildJsonObject {
        put("id", preset.id)
        put("name", preset.name.en.ifEmpty { preset.shortName })
        put("instrument", preset.instrument)
        put("dsp_profile", preset.dspProfile.ifEmpty { defaultDspProfileFor(preset.instrument) })
        put("family", "custom")
        put("variant", "${preset.strings.size}-string")
        put("category", "custom")
        put("headstock_type", preset.headstockType.ifEmpty { "custom" })
        put("accidental_context", preset.accidentalContext.ifEmpty { "sharps" })
        put("paired_courses", preset.pairedCourses)
        preset.createdAtUnixS?.let { put("created_at_unix_s", it) }
        preset.updatedAtUnixS?.let { put("updated_at_unix_s", it) }
        put(
            "strings",
            buildJsonArray {
                preset.strings.forEach { s ->
                    add(
                        buildJsonObject {
                            put("id", s.id)
                            put("label", s.label)
                            put("octave", s.octave)
                            put("midi", s.midi)
                            put("side", s.side)
                            put("position", s.position)
                            put("gauge", s.gauge)
                            put("string_number", s.stringNumber)
                            s.courseId?.let { put("course_id", it) }
                            s.courseRole?.let { put("course_role", it) }
                        }
                    )
                }
            },
        )
    }
}
