package com.lixiaolai.tonus.core

enum class RhythmAttackKind {
    NONE,
    CHUCK,
    STRUM_DOWN,
    STRUM_UP,
    PLUCK,
}

data class ScheduledRhythmEvent(
    val barIndex: Int,
    val stepIndex: Int,
    val startMs: Double,
    val durationMs: Double,
    val chordId: String,
    val chordMidi: List<Int>,
    val attackKind: RhythmAttackKind,
    val targetMidis: List<Int>,
    val targetStrings: List<Int>,
    val accent: Boolean,
)

data class TrainerSlotSpec(
    val openMidis: IntArray,
    val frets: IntArray,
    val numStrings: Int,
    val rootPc: Int,
    val bassPc: Int,
    val primaryBassString: Int,
    val altBassString: Int,
    val lowestBassString: Int,
    val beats: Int = 0,
)

/**
 * Shared deterministic rhythm sequencer timing & event resolver mirroring
 * `core/tonus-dsp/src/metronome.rs` (`MetronomeClock`) and `sequencer.rs` (`PatternSequencer`).
 */
object TonusRhythmSequencer {
    private val GUITAR_OPEN_MIDIS = intArrayOf(40, 45, 50, 55, 59, 64)

    private val SEED_TO_CORE_PATTERN_INDEX: Map<String, Int> = mapOf(
        "folk-island" to 1,       // strum-folk-island
        "pop-basic-8" to 3,       // strum-pop-8
        "rock-drive" to 6,        // strum-rock-drive
        "waltz-34" to 9,          // strum-waltz-34
        "pick-5323" to 13,        // pick-pop-arpeggio
        "pick-travis" to 14,      // pick-travis
        "pick-68-ballad" to 16,   // pick-68-ballad
        "groove-blues" to 11,     // strum-blues-shuffle
        "groove-reggae" to 8,     // strum-reggae-skank
        "groove-bossa" to 18,     // pick-bossa
    )

    val DEFAULT_CHORDS: List<RhythmChordRef> = listOf(
        RhythmChordRef(id = "C", label = "C", midi = listOf(48, 52, 55, 60, 64)),
        RhythmChordRef(id = "G", label = "G", midi = listOf(43, 47, 50, 55, 59, 67)),
        RhythmChordRef(id = "Am", label = "Am", midi = listOf(45, 52, 57, 60, 64)),
        RhythmChordRef(id = "F", label = "F", midi = listOf(41, 48, 53, 57, 60, 65)),
    )

    private val SEED_TO_PATTERN_I18N_KEY: Map<String, String> = mapOf(
        "folk-island" to "strum-folk-island",
        "pop-basic-8" to "strum-pop-8",
        "rock-drive" to "strum-rock-drive",
        "waltz-34" to "strum-waltz-34",
        "pick-5323" to "pick-pop-arpeggio",
        "pick-travis" to "pick-travis",
        "pick-68-ballad" to "pick-68-ballad",
        "groove-blues" to "strum-blues-shuffle",
        "groove-reggae" to "strum-reggae-skank",
        "groove-bossa" to "pick-bossa",
    )

    fun seedPatternIndex(patternId: String): Int? = SEED_TO_CORE_PATTERN_INDEX[patternId]

    fun localizedPatternKey(patternId: String): String = SEED_TO_PATTERN_I18N_KEY[patternId] ?: patternId

    fun isCompoundDottedQuarter(pattern: RhythmPatternModel): Boolean =
        pattern.compound68 &&
            (pattern.bpmReference == "dotted_quarter" || pattern.timeSigNum == 6 || pattern.timeSigNum == 12)

    fun beatsPerBar(pattern: RhythmPatternModel): Int =
        if (isCompoundDottedQuarter(pattern)) {
            if (pattern.timeSigNum == 12) 4 else 2
        } else {
            pattern.timeSigNum.coerceIn(1, 16)
        }

    fun subdivisionsPerBeat(pattern: RhythmPatternModel): Int {
        if (pattern.steps.isEmpty()) return 1
        if (isCompoundDottedQuarter(pattern)) return 3
        val beats = beatsPerBar(pattern)
        return (pattern.steps.size / beats).coerceIn(1, 4)
    }

    /**
     * Exact step durations in milliseconds matching `MetronomeClock`:
     * - Compound 6/8 (`bpm_reference == "dotted_quarter"`): `60_000 / bpm / 3` per eighth step.
     * - Duple subdivisions (`subs == 2`) with `swing_bps` (`5000..7500`):
     *   `even = beatMs * swing_bps / 10_000`, `odd = beatMs - even` (beat sum preserved).
     */
    fun stepDurationsMs(pattern: RhythmPatternModel): List<Double> {
        val count = pattern.steps.size
        if (count == 0) return emptyList()
        val bpm = pattern.bpm.coerceIn(20.0, 300.0)
        val beatMs = 60_000.0 / bpm
        val subs = subdivisionsPerBeat(pattern)
        val swing = pattern.swingBps.coerceIn(5000, 7500)
        val applySwing = !isCompoundDottedQuarter(pattern) && subs == 2 && swing != 5000

        return List(count) { idx ->
            if (applySwing) {
                val evenMs = beatMs * (swing / 10_000.0)
                if (idx % 2 == 0) evenMs else (beatMs - evenMs)
            } else {
                beatMs / subs.toDouble()
            }
        }
    }

    fun barDurationMs(pattern: RhythmPatternModel): Double = stepDurationsMs(pattern).sum()

    fun resolveProgression(
        chords: List<RhythmChordRef>,
        progressionLoop: List<String>,
    ): List<RhythmChordRef> {
        if (chords.isEmpty()) return DEFAULT_CHORDS
        if (progressionLoop.isEmpty()) return chords
        val byId = chords.associateBy { it.id }
        val resolved = progressionLoop.mapNotNull { byId[it] }
        return resolved.ifEmpty { chords }
    }

    fun resolveStepStrings(step: RhythmStepModel, chordMidi: List<Int>): Pair<List<Int>, List<Int>> {
        if (chordMidi.isEmpty()) return emptyList<Int>() to emptyList()
        val offset = (GUITAR_OPEN_MIDIS.size - chordMidi.size).coerceAtLeast(0)
        return if (step.strings.isNotEmpty()) {
            val mappedStrings = step.strings.map { it.coerceIn(0, GUITAR_OPEN_MIDIS.lastIndex) }
            val midis = mappedStrings.map { s ->
                val idx = (s - offset).coerceIn(0, chordMidi.lastIndex)
                chordMidi[idx]
            }
            mappedStrings to midis
        } else {
            val bassIdx = 0
            val bassStr = (offset).coerceIn(0, GUITAR_OPEN_MIDIS.lastIndex)
            listOf(bassStr) to listOf(chordMidi[bassIdx])
        }
    }

    fun resolveAttack(
        step: RhythmStepModel,
        chordMidi: List<Int>,
    ): Triple<RhythmAttackKind, List<Int>, List<Int>> {
        val offset = (GUITAR_OPEN_MIDIS.size - chordMidi.size).coerceAtLeast(0)
        val allStrings = chordMidi.indices.map { offset + it }
        return when (step.type) {
            "~", "-" -> Triple(RhythmAttackKind.NONE, emptyList(), emptyList())
            "X" -> Triple(RhythmAttackKind.CHUCK, emptyList(), emptyList())
            "D" -> Triple(RhythmAttackKind.STRUM_DOWN, chordMidi, allStrings)
            "U" -> Triple(RhythmAttackKind.STRUM_UP, chordMidi.asReversed(), allStrings.asReversed())
            "P", "i", "m", "a" -> {
                val (strs, midis) = resolveStepStrings(step, chordMidi)
                Triple(RhythmAttackKind.PLUCK, midis, strs)
            }
            else -> Triple(RhythmAttackKind.NONE, emptyList(), emptyList())
        }
    }

    fun buildBarEvents(
        pattern: RhythmPatternModel,
        progression: List<RhythmChordRef>,
        barIndex: Int,
        startTimeMs: Double = 0.0,
    ): List<ScheduledRhythmEvent> {
        val durations = stepDurationsMs(pattern)
        if (durations.isEmpty()) return emptyList()
        val chords = progression.ifEmpty { DEFAULT_CHORDS }
        val chord = chords[barIndex % chords.size]
        val out = ArrayList<ScheduledRhythmEvent>(durations.size)
        var cursorMs = startTimeMs
        for (stepIdx in pattern.steps.indices) {
            val step = pattern.steps[stepIdx]
            val durMs = durations[stepIdx]
            val (kind, midis, strs) = resolveAttack(step, chord.midi)
            out.add(
                ScheduledRhythmEvent(
                    barIndex = barIndex,
                    stepIndex = stepIdx,
                    startMs = cursorMs,
                    durationMs = durMs,
                    chordId = chord.id,
                    chordMidi = chord.midi,
                    attackKind = kind,
                    targetMidis = midis,
                    targetStrings = strs,
                    accent = step.accent == true,
                )
            )
            cursorMs += durMs
        }
        return out
    }

    fun buildSequence(
        pattern: RhythmPatternModel,
        progression: List<RhythmChordRef>,
        bars: Int,
    ): List<ScheduledRhythmEvent> {
        if (bars <= 0 || pattern.steps.isEmpty()) return emptyList()
        val out = ArrayList<ScheduledRhythmEvent>(bars * pattern.steps.size)
        var cursorMs = 0.0
        for (bar in 0 until bars) {
            val barEvents = buildBarEvents(pattern, progression, bar, cursorMs)
            out.addAll(barEvents)
            cursorMs += barDurationMs(pattern)
        }
        return out
    }

    fun buildTrainerSlots(progression: List<RhythmChordRef>, beatsPerBar: Int): List<TrainerSlotSpec> {
        val chords = progression.ifEmpty { DEFAULT_CHORDS }.take(8)
        return chords.map { chord ->
            val frets = IntArray(8) { -1 }
            val offset = (GUITAR_OPEN_MIDIS.size - chord.midi.size).coerceAtLeast(0)
            for (i in chord.midi.indices) {
                val s = offset + i
                if (s in 0 until 6) {
                    frets[s] = (chord.midi[i] - GUITAR_OPEN_MIDIS[s]).coerceAtLeast(0)
                }
            }
            val rootPc = ((chord.midi.firstOrNull() ?: 48) % 12 + 12) % 12
            val primaryBass = offset.coerceIn(0, 5)
            val altBass = if (primaryBass > 0 && frets[primaryBass - 1] >= 0) primaryBass - 1 else (primaryBass + 1).coerceAtMost(5)
            TrainerSlotSpec(
                openMidis = IntArray(8) { idx -> if (idx < GUITAR_OPEN_MIDIS.size) GUITAR_OPEN_MIDIS[idx] else 0 },
                frets = frets,
                numStrings = 6,
                rootPc = rootPc,
                bassPc = -1,
                primaryBassString = primaryBass,
                altBassString = altBass,
                lowestBassString = primaryBass,
                beats = beatsPerBar.coerceIn(1, 64),
            )
        }
    }
}
