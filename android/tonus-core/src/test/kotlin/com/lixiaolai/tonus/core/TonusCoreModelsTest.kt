package com.lixiaolai.tonus.core

import java.io.File
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class TonusCoreModelsTest {
    private fun loadRhythmsSeed(): RhythmsSeedDoc {
        val candidates = listOf(
            File("../contracts/rhythms_seed.json"),
            File("../../contracts/rhythms_seed.json"),
            File("contracts/rhythms_seed.json"),
        )
        val seedFile = candidates.firstOrNull { it.exists() }
            ?: error("Could not locate contracts/rhythms_seed.json from ${File(".").absolutePath}")
        val json = Json { ignoreUnknownKeys = true }
        return json.decodeFromString(seedFile.readText(Charsets.UTF_8))
    }

    @Test
    fun enharmonicFallbackRespectsContextAndOverrides() {
        assertEquals("Db", TonusTheoryBridge.spellNote(61, TonusAccidentalKind.AUTO, tuningIsFlat = true))
        assertEquals("C#", TonusTheoryBridge.spellNote(61, TonusAccidentalKind.AUTO, tuningIsFlat = false))
        assertEquals("Eb", TonusTheoryBridge.spellNote(63, TonusAccidentalKind.FLATS, tuningIsFlat = false))
        assertEquals("D#", TonusTheoryBridge.spellNote(63, TonusAccidentalKind.SHARPS, tuningIsFlat = true))
    }

    @Test
    fun all22LocalesAndAliasesResolveCleanly() {
        assertEquals(22, TonusLang.entries.size)
        for (lg in TonusLang.entries) {
            assertEquals(lg, TonusLang.fromCode(lg.code))
            assertEquals(lg, TonusLang.fromCode(lg.code.uppercase()))
        }
        assertEquals(TonusLang.ZH, TonusLang.fromCode("zh-Hans"))
        assertEquals(TonusLang.ZH, TonusLang.fromCode("zh_CN"))
        assertEquals(TonusLang.ZH_HANT, TonusLang.fromCode("zh-TW"))
        assertEquals(TonusLang.PT_BR, TonusLang.fromCode("pt"))
        assertEquals(TonusLang.HE, TonusLang.fromCode("iw"))
        assertEquals(TonusLang.ID, TonusLang.fromCode("in"))
        assertTrue(TonusLang.AR.isRtl)
        assertTrue(TonusLang.HE.isRtl)

        val codec = Json { encodeDefaults = true; ignoreUnknownKeys = true }
        val encoded = codec.encodeToString(TonusPersistedState.serializer(), TonusPersistedState(lang = "fr", tunedStrings = listOf("E2")))
        assertTrue(encoded.contains("\"language\":\"fr\""))
        assertEquals("fr", codec.decodeFromString(TonusPersistedState.serializer(), encoded).lang)
        // Cross-boundary replay: Rust TonusStateV1 emits tuned_strings as an object ({} or {"E2":true}).
        val rustEmpty = """{"schema_version":1,"language":"ar","theme":"emerald","headstock_style":"acoustic","string_material":"steel","preset_id":"guitar-standard","tuned_strings":{}}"""
        val decodedEmpty = codec.decodeFromString(TonusPersistedState.serializer(), rustEmpty)
        assertEquals("ar", decodedEmpty.lang)
        assertTrue(decodedEmpty.tunedStrings.isEmpty())
        val rustMap = """{"schema_version":1,"language":"he","theme":"emerald","headstock_style":"acoustic","string_material":"steel","preset_id":"guitar-standard","tuned_strings":{"E2":true,"A2":false}}"""
        val decodedMap = codec.decodeFromString(TonusPersistedState.serializer(), rustMap)
        assertEquals("he", decodedMap.lang)
        assertEquals(listOf("E2"), decodedMap.tunedStrings)
        // Legacy fallback when TonusNative is unavailable: old `lang` field + array tuned_strings.
        val legacy = """{"schema_version":1,"lang":"ja","tuned_strings":["E2","G3"]}"""
        val decodedLegacy = codec.decodeFromString(TonusPersistedState.serializer(), legacy)
        assertEquals("ja", decodedLegacy.lang)
        assertEquals(listOf("E2", "G3"), decodedLegacy.tunedStrings)
        // Every rhythm seed ID maps to an existing contract key in en.json.
        val rDoc = loadRhythmsSeed()
        val enJson = Json.parseToJsonElement(
            listOf(File("../contracts/i18n/en.json"), File("../../contracts/i18n/en.json"), File("contracts/i18n/en.json"))
                .first { it.exists() }.readText(Charsets.UTF_8)
        )
        val enPatterns = (enJson as kotlinx.serialization.json.JsonObject)["patterns"] as kotlinx.serialization.json.JsonObject
        for (pat in rDoc.patterns) {
            val mapped = TonusRhythmSequencer.localizedPatternKey(pat.id)
            assertTrue("Missing patterns.$mapped for seed ${pat.id}", enPatterns.containsKey(mapped))
        }
    }

    @Test
    fun snapshotParsesFlatNativeArraySafely() {
        val snap = TonusFrameSnapshot.fromDoubleArray(doubleArrayOf(
            42.0, 146.832, 146.832, 0.4, 0.99, 0.2, -12.5,
            50.0, 2.0, 5.0, 3.0, 1.0, 0.0, 0.0, 0.0, 1.0, 7.0, 72000.0
        ))
        assertEquals(42L, snap.frameIndex)
        assertEquals(TonusSignalKind.PITCH, snap.signalState)
        assertEquals(TonusDirectionKind.PERFECT, snap.direction)
        assertTrue(snap.inTune)
        assertEquals(7L, snap.metroBarCount)
    }

    @Test
    fun fallbackChordSolverRespectsCapoBounds() {
        val bm = SeedChordModel(
            id = "Bm", name = "Bm", rootPc = 11, quality = "minor", category = "minor",
            pitchClasses = listOf(11, 2, 6), requiredPitchClasses = listOf(11, 2),
            frets = listOf(-1, 2, 4, 4, 3, 2), fingers = listOf(0, 1, 3, 4, 2, 1),
            baseFret = 2, barre = SeedBarre(2, 1, 5), tip = LocalizedText(en = "Barre")
        )
        val out = TonusTheoryBridge.solveChords(bm, capoFret = 2, openMidis = intArrayOf(40, 45, 50, 55, 59, 64))
        assertTrue(out.isNotEmpty())
        assertTrue(out.first().frets.all { it == -1 || it >= 2 })
    }

    @Test
    fun sharedSequencerFixes68BalladSwingAndStraight44Control() {
        val doc = loadRhythmsSeed()
        val progression = TonusRhythmSequencer.resolveProgression(doc.effectiveChords, doc.progressionLoop)
        assertEquals(listOf("C", "G", "Am", "F"), progression.map { it.id })

        // 1. 6/8 slow ballad at 58 dotted-quarters/min: 2 dotted beats/bar = 2068.97 ms (NOT 3102 ms!)
        val ballad68 = doc.patterns.first { it.id == "pick-68-ballad" }
        assertTrue(ballad68.compound68)
        assertEquals("dotted_quarter", ballad68.bpmReference)
        val balladEvents = TonusRhythmSequencer.buildSequence(ballad68, progression, bars = 2)
        assertEquals(12, balladEvents.size)
        val expectedBarMs = (2.0 * 60_000.0) / 58.0 // ~2068.9655 ms
        val expectedStepMs = expectedBarMs / 6.0     // ~344.8276 ms
        assertEquals(expectedBarMs, TonusRhythmSequencer.barDurationMs(ballad68), 0.05)
        for (i in 0 until 12) {
            assertEquals(i * expectedStepMs, balladEvents[i].startMs, 0.05)
        }
        // Bar 0 = C chord with distinct strings [0, 3, 4, 5, 4, 3] -> [48, 55, 60, 64, 60, 55]
        assertEquals(listOf("C", "G"), listOf(balladEvents[0].chordId, balladEvents[6].chordId))
        assertEquals(listOf(48, 55, 60, 64, 60, 55), balladEvents.take(6).map { it.targetMidis.single() })
        // Bar 1 = G chord -> string 0 bass is 43, treble strings [55, 59, 67]
        assertEquals(listOf(43, 55, 59, 67, 59, 55), balladEvents.drop(6).map { it.targetMidis.single() })

        // 2. Blues shuffle at 100 BPM with swing_bps=6600: beat=600 ms, even=396 ms, odd=204 ms
        val blues = doc.patterns.first { it.id == "groove-blues" }
        assertEquals(6600, blues.swingBps)
        val bluesEvents = TonusRhythmSequencer.buildSequence(blues, progression, bars = 1)
        assertEquals(2400.0, TonusRhythmSequencer.barDurationMs(blues), 0.05)
        val expectedBluesTimes = listOf(0.0, 396.0, 600.0, 996.0, 1200.0, 1596.0, 1800.0, 2196.0)
        bluesEvents.forEachIndexed { idx, ev ->
            assertEquals(expectedBluesTimes[idx], ev.startMs, 0.05)
        }
        assertEquals(RhythmAttackKind.STRUM_DOWN, bluesEvents[0].attackKind)
        assertEquals(RhythmAttackKind.STRUM_UP, bluesEvents[1].attackKind)
        assertEquals(RhythmAttackKind.CHUCK, bluesEvents[2].attackKind)

        // 3. Straight 4/4 control (folk-island at 96 BPM, swing_bps=5000): uniform 312.5 ms steps, ties emit NONE
        val folk = doc.patterns.first { it.id == "folk-island" }
        assertEquals(5000, folk.swingBps)
        val folkEvents = TonusRhythmSequencer.buildSequence(folk, progression, bars = 4)
        assertEquals(32, folkEvents.size)
        val straightStepMs = (60_000.0 / 96.0) / 2.0 // 312.5 ms
        assertEquals(2500.0, TonusRhythmSequencer.barDurationMs(folk), 0.05)
        assertEquals(straightStepMs, folkEvents[0].durationMs, 0.01)
        assertEquals(straightStepMs, folkEvents[1].durationMs, 0.01)
        assertEquals(RhythmAttackKind.NONE, folkEvents[1].attackKind)
        assertEquals(RhythmAttackKind.NONE, folkEvents[4].attackKind)
        assertEquals(listOf("C", "G", "Am", "F"), listOf(0, 8, 16, 24).map { folkEvents[it].chordId })
    }
}
