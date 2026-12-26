package com.lixiaolai.tonus

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import com.lixiaolai.tonus.core.LocalizedText
import com.lixiaolai.tonus.core.RhythmsSeedDoc
import com.lixiaolai.tonus.core.SeedChordModel
import com.lixiaolai.tonus.core.TonusDirectionKind
import com.lixiaolai.tonus.core.TonusFrameSnapshot
import com.lixiaolai.tonus.core.TonusCatalog
import com.lixiaolai.tonus.core.TonusHeadstockStyle
import com.lixiaolai.tonus.core.TonusInstrumentKind
import com.lixiaolai.tonus.core.TonusLang
import com.lixiaolai.tonus.core.TonusSignalKind
import com.lixiaolai.tonus.core.TonusThemeId
import com.lixiaolai.tonus.core.TrainerSlotSpec
import com.lixiaolai.tonus.core.TuningStringDef
import com.lixiaolai.tonus.core.TuningsSeedDoc
import com.lixiaolai.tonus.data.CustomTuningDraft
import com.lixiaolai.tonus.data.TonusAudioBackend
import com.lixiaolai.tonus.data.TonusStore
import com.lixiaolai.tonus.data.TonusTransportOwner
import com.lixiaolai.tonus.data.buildPresetChipGroups
import com.lixiaolai.tonus.data.dispose
import com.lixiaolai.tonus.data.pluckString
import com.lixiaolai.tonus.data.processPollSnapshot
import com.lixiaolai.tonus.data.reconcileHardwareState
import com.lixiaolai.tonus.data.resetMetronome
import com.lixiaolai.tonus.data.saveCustomTuning
import com.lixiaolai.tonus.data.searchCatalogPresets
import com.lixiaolai.tonus.data.strumChord
import com.lixiaolai.tonus.data.tapTempo
import com.lixiaolai.tonus.data.toggleMetronome
import com.lixiaolai.tonus.data.toggleMic
import com.lixiaolai.tonus.data.toggleRhythmPlayback
import com.lixiaolai.tonus.ui.components.TunerDirectionPillState
import com.lixiaolai.tonus.ui.components.TunerGaugeMath
import com.lixiaolai.tonus.ui.BookPaneSlot
import com.lixiaolai.tonus.ui.components.computeSafePegHitDp
import com.lixiaolai.tonus.ui.components.electricKnobCentersPct
import com.lixiaolai.tonus.ui.resolveBookPaneSlots
import com.lixiaolai.tonus.ui.resolveContentPaneCount
import com.lixiaolai.tonus.ui.theme.TonusStudioColors
import com.lixiaolai.tonus.ui.theme.contrastInkOn
import com.lixiaolai.tonus.ui.theme.extraColorsFor
import com.lixiaolai.tonus.ui.theme.staticColorSchemeFor
import com.spina.tonus.generated.SpinaAdaptive
import com.spina.tonus.generated.SpinaNavPattern
import com.spina.tonus.generated.SpinaPosture
import com.spina.tonus.generated.SpinaSizeClass
import kotlin.math.max
import kotlin.math.min
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

private class FakeTonusAudioBackend(var allowCapture: Boolean = true) : TonusAudioBackend {
    override val isAvailable: Boolean = true
    var outputRunning: Boolean = false
    var captureRunning: Boolean = false
    var startOutputCalls: Int = 0
    var startCaptureCalls: Int = 0
    var stopCaptureCalls: Int = 0
    var stopAudioCalls: Int = 0
    val metroCmds = mutableListOf<Int>()
    val metroConfigCalls = mutableListOf<Triple<Int, Int, Boolean>>()
    val pluckedMidis = mutableListOf<Int>()
    val chordMidis = mutableListOf<List<Int>>()
    val trainerConfigs = mutableListOf<Triple<Int, Int, Int>>() // (patternIndex, baseBpmMilli, swingBps)
    val trainerCmds = mutableListOf<Int>()
    var allowMetroStop: Boolean = true
    var allowTrainerStop: Boolean = true

    override fun isRunning(): Boolean = outputRunning
    override fun isCaptureRunning(): Boolean = captureRunning
    override fun lastError(): String = if (allowCapture) "" else "Mic permission denied"

    override fun startOutputAudio(
        a4MilliHz: Int,
        tolCentiCents: Int,
        chimeBlankMs: Int,
        noiseGateRms: Float,
        manualStringIndex: Int,
        instrument: Int,
        material: Int,
        temperament: Int,
        accidentalPref: Int,
        soundEnabled: Boolean,
        routeIsSpeaker: Boolean,
        stringMidis: IntArray,
    ): Boolean {
        startOutputCalls += 1
        outputRunning = true
        return true
    }

    override fun startCapture(): Boolean {
        startCaptureCalls += 1
        if (!outputRunning || !allowCapture) {
            captureRunning = false
            return false
        }
        captureRunning = true
        return true
    }

    override fun stopCapture() {
        stopCaptureCalls += 1
        captureRunning = false
    }

    override fun stopAudio() {
        stopAudioCalls += 1
        captureRunning = false
        outputRunning = false
    }

    override fun updateRuntime(
        a4MilliHz: Int, tolCentiCents: Int, chimeBlankMs: Int, noiseGateRms: Float,
        manualStringIndex: Int, instrument: Int, material: Int, temperament: Int,
        accidentalPref: Int, soundEnabled: Boolean, routeIsSpeaker: Boolean, stringMidis: IntArray,
    ) {}

    override fun configureMetronome(
        bpmMilli: Int, timeSigNum: Int, timeSigDen: Int, compound68: Boolean,
        bpmReference: Int, subdivision: Int, voice: Int, swingBps: Int, accents: ByteArray,
        trainerEnabled: Boolean, trainerBarsPerStep: Int, trainerTargetBpmMilli: Int, trainerStepBpmMilli: Int,
    ) {
        metroConfigCalls.add(Triple(timeSigNum, timeSigDen, compound68))
    }

    override fun metroTransport(cmd: Int): Boolean {
        metroCmds.add(cmd)
        if (cmd == 1 || cmd == 2) return allowMetroStop
        return true
    }
    override fun triggerPluck(midiOrFreqMilliHz: Int, material: Int) { pluckedMidis.add(midiOrFreqMilliHz) }
    override fun triggerChuck() {}
    override fun triggerChord(
        midis: IntArray, direction: Int, velocity: Float, spreadMs: Float, material: Int, dampPrev: Boolean,
    ) {
        chordMidis.add(midis.toList())
    }
    override fun stopStrings(fadeMs: Float) {}

    override fun configureTrainer(
        mode: Int, patternIndex: Int, chordCount: Int, beatsPerChord: Int, countInBars: Int,
        speedPct: Int, clickMix: Int, material: Int, micCheckEnabled: Boolean, baseBpmMilli: Int,
        rampEnabled: Boolean, rampBarsPerStep: Int, rampTargetBpmMilli: Int, rampStepBpmMilli: Int,
        swingBps: Int, slots: List<TrainerSlotSpec>,
    ): Boolean {
        trainerConfigs.add(Triple(patternIndex, baseBpmMilli, swingBps))
        return true
    }

    override fun trainerTransport(cmd: Int): Boolean {
        trainerCmds.add(cmd)
        if (cmd == 1) return allowTrainerStop
        return true
    }
    override fun readTrainerFrame(): IntArray = IntArray(14)
    override fun readSnapshot(): DoubleArray = DoubleArray(18)
}

class TonusAppUnitTest {
    private fun loadRhythmsSeed(): RhythmsSeedDoc {
        val candidates = listOf(
            File("../contracts/rhythms_seed.json"),
            File("../../contracts/rhythms_seed.json"),
            File("contracts/rhythms_seed.json"),
        )
        val seedFile = candidates.firstOrNull { it.exists() }
            ?: error("Could not locate contracts/rhythms_seed.json")
        return Json { ignoreUnknownKeys = true }.decodeFromString(seedFile.readText(Charsets.UTF_8))
    }

    @Test
    fun themeLanguageAndHeadstockCountsMatchContracts() {
        assertEquals(4, TonusThemeId.entries.size)
        assertEquals(22, TonusLang.entries.size)
        assertEquals(4, TonusHeadstockStyle.entries.size)
        assertFalse(TonusThemeId.PAPER.prefersDark)
        assertTrue(TonusThemeId.EMERALD.prefersDark)
        // Verify distinct light vs dark surface polarity
        assertTrue(staticColorSchemeFor(TonusThemeId.PAPER).background != staticColorSchemeFor(TonusThemeId.EMERALD).background)
    }

    @Test
    fun heroDisplayMidiPrefersMatchedTargetStringOverRawDetectedMidi() {
        val guitarStrings = listOf(
            TuningStringDef(id = "E2", label = "E", octave = 2, midi = 40, side = "left", position = 1, gauge = 6, stringNumber = 6),
            TuningStringDef(id = "A2", label = "A", octave = 2, midi = 45, side = "left", position = 2, gauge = 5, stringNumber = 5),
        )
        // E2 (+60c sharp -> detectedMidi flips to F2=41, or -100c flat -> D#2=39) still anchors to E2 (40)
        assertEquals(40, TunerGaugeMath.heroDisplayMidi(hasPitch = true, matchedStringIndex = 0, detectedMidi = 41, presetStrings = guitarStrings))
        assertEquals(40, TunerGaugeMath.heroDisplayMidi(hasPitch = true, matchedStringIndex = 0, detectedMidi = 39, presetStrings = guitarStrings))
        // Chromatic / unmatched (-1) falls back to raw detectedMidi
        assertEquals(41, TunerGaugeMath.heroDisplayMidi(hasPitch = true, matchedStringIndex = -1, detectedMidi = 41, presetStrings = guitarStrings))
        // No pitch returns null
        assertNull(TunerGaugeMath.heroDisplayMidi(hasPitch = false, matchedStringIndex = 0, detectedMidi = 40, presetStrings = guitarStrings))
    }

    @Test
    fun dualZoneNeedleNormAndDirectionPillHysteresis() {
        assertEquals(0f, TunerGaugeMath.needleNorm(0f, hasSignal = true), 1e-6f)
        assertEquals(0.35f, TunerGaugeMath.needleNorm(25f, hasSignal = true), 1e-6f)
        assertEquals(-0.70f, TunerGaugeMath.needleNorm(-50f, hasSignal = true), 1e-6f)
        val norm100 = TunerGaugeMath.needleNorm(100f, hasSignal = true)
        assertTrue(norm100 > 0.70f && norm100 < 1.0f)
        assertEquals(1.0f, TunerGaugeMath.needleNorm(230f, hasSignal = true), 1e-6f)
        assertEquals(-1.0f, TunerGaugeMath.needleNorm(-300f, hasSignal = true), 1e-6f)
        assertEquals(0f, TunerGaugeMath.needleNorm(25f, hasSignal = false), 1e-6f)

        val pill = TunerDirectionPillState()
        assertFalse(pill.update(hasSignal = true, inTune = false, cents = 7f, toleranceCents = 4f, matchedStringIndex = 0))
        assertTrue(pill.update(hasSignal = true, inTune = true, cents = 1f, toleranceCents = 4f, matchedStringIndex = 0))
        assertTrue(pill.update(hasSignal = true, inTune = false, cents = 8f, toleranceCents = 4f, matchedStringIndex = 0))
        assertFalse(pill.update(hasSignal = true, inTune = false, cents = 8f, toleranceCents = 4f, matchedStringIndex = 1))
    }

    @Test
    fun coldOutputFeaturesWorkWithoutMicAndStopListenPreservesPlayback() {
        val backend = FakeTonusAudioBackend(allowCapture = false)
        val store = TonusStore(context = null, audioBackend = backend, mainDispatcher = Dispatchers.Unconfined, persistEnabled = false)
        val rDoc = loadRhythmsSeed()
        store.rhythms = rDoc.patterns
        store.rhythmChords = rDoc.effectiveChords
        store.rhythmProgressionLoop = rDoc.progressionLoop

        try {
            // 1. Cold metronome starts output-only with zero capture attempts even if mic permission denied
            store.toggleMetronome()
            assertTrue(store.metroRunning)
            assertFalse(store.micActive)
            assertTrue(backend.outputRunning)
            assertFalse(backend.captureRunning)
            assertEquals(1, backend.startOutputCalls)
            assertEquals(0, backend.startCaptureCalls)
            assertEquals(listOf(0), backend.metroCmds)

            // 2. Cold pluck & chord audition work output-only
            store.pluckString(
                TuningStringDef("E2", "E", 2, 40, "left", 1, 6, 6),
                0,
            )
            assertEquals(listOf(40), backend.pluckedMidis)
            val cChord = SeedChordModel(
                id = "C", name = "C", rootPc = 0, quality = "major", category = "major",
                pitchClasses = listOf(0, 4, 7), requiredPitchClasses = listOf(0, 4),
                frets = listOf(-1, 3, 2, 0, 1, 0), fingers = listOf(0, 3, 2, 0, 1, 0),
                baseFret = 1, tip = LocalizedText(en = "C"),
            )
            store.strumChord(cChord)
            assertEquals(listOf(listOf(48, 52, 55, 60, 64)), backend.chordMidis)
            assertEquals(0, backend.startCaptureCalls)

            // 3. Failed Listen while metronome is playing keeps metronome output alive
            store.toggleMic()
            assertFalse(store.micActive)
            assertTrue(store.metroRunning)
            assertTrue(backend.outputRunning)
            assertEquals(0, backend.stopAudioCalls)

            // 4. Grant mic -> Listen starts capture, receives pitch, then Stop Listen mid-playback
            backend.allowCapture = true
            store.toggleMic()
            assertTrue(store.micActive)
            assertTrue(backend.captureRunning)
            val pitchSnap = TonusFrameSnapshot(
                frameIndex = 10L,
                frequencyHz = 110f,
                targetFrequencyHz = 110f,
                cents = 0f,
                confidence = 0.98f,
                rms = 0.1f,
                db = -20f,
                detectedMidi = 45,
                matchedStringIndex = 1,
                signalState = TonusSignalKind.PITCH,
                direction = TonusDirectionKind.PERFECT,
                inTune = true,
                metroBeatIndex = 2,
                metroBarCount = 3L,
            )
            store.processPollSnapshot(pitchSnap)
            assertEquals(110f, store.frame.frequencyHz, 1e-4f)
            assertEquals(1, store.trail.size)

            // Stop Listen mid-playback: stops ONLY capture, keeps metronome running, clears pitch & trail
            store.toggleMic()
            assertFalse(store.micActive)
            assertFalse(backend.captureRunning)
            assertTrue(backend.outputRunning)
            assertTrue(store.metroRunning)
            assertEquals(1, backend.stopCaptureCalls)
            assertEquals(0, backend.stopAudioCalls)
            assertEquals(0f, store.frame.frequencyHz, 1e-4f)
            assertEquals(TonusSignalKind.IDLE, store.frame.signalState)
            assertTrue(store.trail.isEmpty())

            // Polling after Listen stopped updates metronome beat/bar but NEVER updates tuner pitch/trail
            store.processPollSnapshot(pitchSnap.copy(metroBeatIndex = 3, metroBarCount = 4L))
            assertEquals(3, store.metroBeatIndex)
            assertEquals(4L, store.metroBarCount)
            assertEquals(0f, store.frame.frequencyHz, 1e-4f)
            assertTrue(store.trail.isEmpty())

            // 5. Cold rhythm routes through shared PatternSequencer with exact 6/8 & swing BPM/swingBps
            val ballad68 = rDoc.patterns.first { it.id == "pick-68-ballad" }
            store.toggleRhythmPlayback(ballad68)
            assertTrue(store.rhythmPlaying)
            assertFalse(store.metroRunning)
            assertEquals(TonusTransportOwner.RHYTHM, store.transportOwner)
            assertEquals(Triple(16, 58_000, 5000), backend.trainerConfigs.last())
            assertEquals(listOf(0), backend.trainerCmds)
        } finally {
            store.dispose()
        }
    }

    @Test
    fun unifiedClockOwnershipProtects68DrillAndReconcilesInputDisconnectAndStopAck() {
        val backend = FakeTonusAudioBackend(allowCapture = true)
        val store = TonusStore(context = null, audioBackend = backend, mainDispatcher = Dispatchers.Unconfined, persistEnabled = false)
        val rDoc = loadRhythmsSeed()
        store.rhythms = rDoc.patterns
        store.rhythmChords = rDoc.effectiveChords
        store.rhythmProgressionLoop = rDoc.progressionLoop
        val ballad68 = rDoc.patterns.first { it.id == "pick-68-ballad" }

        try {
            // 1. Start standalone 4/4 metronome, then start 6/8 native rhythm -> metronome yields ownership.
            store.timeSigNum = 4
            store.timeSigDen = 4
            store.compound68 = false
            store.toggleMetronome()
            assertTrue(store.metroRunning)
            assertEquals(TonusTransportOwner.METRONOME, store.transportOwner)
            val metroConfigsBeforeDrill = backend.metroConfigCalls.size

            store.toggleRhythmPlayback(ballad68)
            assertTrue(store.rhythmPlaying)
            assertFalse(store.metroRunning)
            assertEquals(TonusTransportOwner.RHYTHM, store.transportOwner)

            // 2. Starting Listen during the 6/8 drill MUST NOT reapply standalone 4/4 meter.
            store.toggleMic()
            assertTrue(store.micActive)
            assertEquals(metroConfigsBeforeDrill, backend.metroConfigCalls.size)

            // 3. Input disconnection reconciles micActive=false and clears pitch while keeping 6/8 drill alive.
            store.processPollSnapshot(
                TonusFrameSnapshot(
                    frameIndex = 12L, frequencyHz = 196f, targetFrequencyHz = 196f,
                    cents = 0f, confidence = 0.99f, rms = 0.2f, db = -14f,
                    detectedMidi = 55, matchedStringIndex = 3,
                    signalState = TonusSignalKind.PITCH, direction = TonusDirectionKind.PERFECT,
                    inTune = true, metroBeatIndex = 1, metroBarCount = 2L,
                )
            )
            assertEquals(196f, store.frame.frequencyHz, 1e-4f)
            backend.captureRunning = false
            store.processPollSnapshot(
                TonusFrameSnapshot(
                    frameIndex = 13L, frequencyHz = 196f, targetFrequencyHz = 196f,
                    cents = 0f, confidence = 0.99f, rms = 0.2f, db = -14f,
                    detectedMidi = 55, matchedStringIndex = 3,
                    signalState = TonusSignalKind.PITCH, direction = TonusDirectionKind.PERFECT,
                    inTune = true, metroBeatIndex = 2, metroBarCount = 2L,
                )
            )
            assertFalse(store.micActive)
            assertEquals(0f, store.frame.frequencyHz, 1e-4f)
            assertTrue(store.rhythmPlaying)

            // 4. Rejected trainer Stop keeps rhythmPlaying=true until retry succeeds; after stop, metroRunning is false.
            backend.allowTrainerStop = false
            store.toggleRhythmPlayback(ballad68)
            assertTrue(store.rhythmPlaying)
            assertEquals(TonusTransportOwner.RHYTHM, store.transportOwner)
            backend.allowTrainerStop = true
            store.toggleRhythmPlayback(ballad68)
            assertFalse(store.rhythmPlaying)
            assertFalse(store.metroRunning)
            assertEquals(TonusTransportOwner.NONE, store.transportOwner)
            assertFalse(backend.outputRunning)

            // 5. Rejected metronome Stop keeps metroRunning=true until retry succeeds.
            store.toggleMetronome()
            assertTrue(store.metroRunning)
            backend.allowMetroStop = false
            store.toggleMetronome()
            assertTrue(store.metroRunning)
            assertEquals(TonusTransportOwner.METRONOME, store.transportOwner)
            backend.allowMetroStop = true
            store.toggleMetronome()
            assertFalse(store.metroRunning)
            assertEquals(TonusTransportOwner.NONE, store.transportOwner)

            // 6. Tap/Reset obey RHYTHM ownership and output-stream disconnect clears all active states.
            store.toggleRhythmPlayback(ballad68)
            assertTrue(store.rhythmPlaying)
            assertEquals(TonusTransportOwner.RHYTHM, store.transportOwner)
            val cmdsBeforeTap = backend.metroCmds.size
            store.tapTempo()
            assertEquals(cmdsBeforeTap, backend.metroCmds.size) // Tap is a no-op while RHYTHM owns the clock.
            store.resetMetronome() // Stops rhythm cleanly instead of leaving rhythmPlaying=true.
            assertFalse(store.rhythmPlaying)
            assertFalse(store.metroRunning)
            assertEquals(TonusTransportOwner.NONE, store.transportOwner)
            assertFalse(backend.outputRunning)

            // Output stream disconnect (e.g., Bluetooth route lost) reconciles mic, metro, rhythm, and stale pitch.
            store.toggleRhythmPlayback(ballad68)
            backend.allowCapture = true
            store.toggleMic()
            assertTrue(store.micActive)
            assertTrue(store.rhythmPlaying)
            store.processPollSnapshot(
                TonusFrameSnapshot(
                    frameIndex = 20L, frequencyHz = 146.8f, targetFrequencyHz = 146.8f,
                    cents = 0f, confidence = 0.99f, rms = 0.2f, db = -14f,
                    detectedMidi = 50, matchedStringIndex = 2,
                    signalState = TonusSignalKind.PITCH, direction = TonusDirectionKind.PERFECT,
                    inTune = true, metroBeatIndex = 1, metroBarCount = 3L,
                )
            )
            assertEquals(146.8f, store.frame.frequencyHz, 1e-3f)
            backend.outputRunning = false
            backend.captureRunning = false
            assertTrue(store.reconcileHardwareState())
            assertFalse(store.micActive)
            assertFalse(store.metroRunning)
            assertFalse(store.rhythmPlaying)
            assertEquals(TonusTransportOwner.NONE, store.transportOwner)
            assertEquals(0f, store.frame.frequencyHz, 1e-4f)
        } finally {
            store.dispose()
        }
    }

    @Test
    fun fixtureLockedGuardPreservesStateDuringReconcileAndPolling() {
        val backend = FakeTonusAudioBackend(allowCapture = false)
        val store = TonusStore(context = null, audioBackend = backend, mainDispatcher = Dispatchers.Unconfined, persistEnabled = false)
        try {
            store.fixtureLocked = true
            store.micActive = true
            store.metroRunning = true
            store.rhythmPlaying = true
            store.frame = TonusFrameSnapshot(
                frameIndex = 128L,
                frequencyHz = 146.832f,
                targetFrequencyHz = 146.832f,
                cents = 0.4f,
                confidence = 0.99f,
                rms = 0.24f,
                db = -12.4f,
                detectedMidi = 50,
                matchedStringIndex = 2,
                signalState = TonusSignalKind.PITCH,
                direction = TonusDirectionKind.PERFECT,
                inTune = true,
            )
            store.audioErrorMessage = null

            // Even while hardware backend reports output & capture offline, fixture mode survives untouched.
            backend.outputRunning = false
            backend.captureRunning = false
            assertFalse(store.reconcileHardwareState())
            assertTrue(store.micActive)
            assertTrue(store.metroRunning)
            assertTrue(store.rhythmPlaying)
            assertEquals(146.832f, store.frame.frequencyHz, 1e-4f)
            assertNull(store.audioErrorMessage)

            // Polling snapshot is also ignored while fixtureLocked is true.
            store.processPollSnapshot(TonusFrameSnapshot.EMPTY)
            assertTrue(store.micActive)
            assertEquals(146.832f, store.frame.frequencyHz, 1e-4f)
            assertNull(store.audioErrorMessage)
        } finally {
            store.dispose()
        }
    }

    @Test
    fun tunerGaugeZeroLabelClearsNeedleAndBallAcrossSizesAndFontScales() {
        val cases = listOf(
            Triple(340f, 168f, 14f), // Standard phone 1.0x font scale
            Triple(240f, 168f, 14f), // Compact 2-pane column
            Triple(340f, 168f, 28f), // 2.0x accessibility font scale
            Triple(520f, 168f, 21f), // Tablet wide gauge 1.5x font scale
        )
        for ((wDp, hDp, zeroHDp) in cases) {
            val d = 3f
            val m = TunerGaugeMath.layoutMetrics(wDp * d, hDp * d, zeroHDp * d, d)
            assertTrue("zeroLabelTopYPx >= 0 for $wDp×$hDp", m.zeroLabelTopYPx >= 0f)
            assertTrue("zeroLabelBottomYPx < ballTopYPx for $wDp×$hDp ($zeroHDp)", m.zeroLabelBottomYPx < m.ballTopYPx)
            assertTrue("zeroLabelBottomYPx < needleEndYPx for $wDp×$hDp ($zeroHDp)", m.zeroLabelBottomYPx < m.needleEndYPx)
            assertTrue("needleStartYPx <= height for $wDp×$hDp", m.needleStartYPx <= hDp * d)
        }
    }

    private fun contrastRatio(a: Color, b: Color): Float {
        val la = a.luminance()
        val lb = b.luminance()
        return (max(la, lb) + 0.05f) / (min(la, lb) + 0.05f)
    }

    @Test
    fun allFourStaticThemesPassWcagContrastInvariants() {
        for (theme in TonusThemeId.entries) {
            val cs = staticColorSchemeFor(theme)
            val ex = extraColorsFor(theme)
            assertTrue("$theme onPrimary/primary", contrastRatio(cs.onPrimary, cs.primary) >= 4.5f)
            assertTrue("$theme onAccentBright/accentBright", contrastRatio(ex.onAccentBright, ex.accentBright) >= 4.5f)
            assertTrue("$theme accentBright/surfaceContainerLow", contrastRatio(ex.accentBright, cs.surfaceContainerLow) >= 4.5f)
            assertTrue("$theme flatIndicator/surfaceContainerLow", contrastRatio(ex.flatIndicator, cs.surfaceContainerLow) >= 4.5f)
            assertTrue("$theme sharpIndicator/surfaceContainerLow", contrastRatio(ex.sharpIndicator, cs.surfaceContainerLow) >= 4.5f)
            assertTrue("$theme limeIndicator/surfaceContainerLow", contrastRatio(ex.limeIndicator, cs.surfaceContainerLow) >= 4.5f)
            assertTrue("$theme coralIndicator/surfaceContainerLow", contrastRatio(ex.coralIndicator, cs.surfaceContainerLow) >= 4.5f)
            assertTrue("$theme dialTunedText/dialIdleBg", contrastRatio(ex.dialTunedText, TonusStudioColors.dialIdleBg) >= 4.5f)
            assertTrue("$theme onBackground/background", contrastRatio(cs.onBackground, cs.background) >= 7.0f)
            assertTrue("$theme contrastInkOn(flatIndicator)", contrastRatio(contrastInkOn(ex.flatIndicator), ex.flatIndicator) >= 4.5f)
        }
    }

    @Test
    fun adaptiveSizeClassesMapToExpectedMultiPanePostures() {
        val compact = SpinaAdaptive.classify(412.0, 915.0, SpinaPosture.FLAT)
        assertEquals(SpinaSizeClass.COMPACT, compact.sizeClass)
        assertEquals(SpinaNavPattern.BOTTOM_BAR_SINGLE_PANE, compact.navPattern)

        val book = SpinaAdaptive.classify(840.0, 700.0, SpinaPosture.BOOK)
        assertEquals(SpinaSizeClass.EXPANDED, book.sizeClass)
        assertTrue(book.hingeAvoidanceRequired)
        assertTrue(book.effectivePaneCount >= 2)

        val wide = SpinaAdaptive.classify(1280.0, 800.0, SpinaPosture.FLAT)
        assertEquals(SpinaSizeClass.WIDE, wide.sizeClass)
        assertEquals(3, wide.effectivePaneCount)
        assertEquals(SpinaNavPattern.PERMANENT_SIDEBAR_THREE_PANE, wide.navPattern)

        // Verify actual content-pane thresholds shared by all production screens (post rail/drawer deduction)
        assertEquals(1, resolveContentPaneCount(240f))
        assertEquals(1, resolveContentPaneCount(539f))
        assertEquals(2, resolveContentPaneCount(540f))
        assertEquals(2, resolveContentPaneCount(560f)) // 640dp flat - 80dp rail
        assertEquals(2, resolveContentPaneCount(879f))
        assertEquals(3, resolveContentPaneCount(880f))
        assertEquals(3, resolveContentPaneCount(920f)) // 1280dp wide - 360dp drawer

        // Verify Book-mode logical Start/End pane roles mirror cleanly in RTL inside physical LTR hinge row.
        // Rendered Compose clipping, hinge-relative coordinates, and zh-Hans/ja glyph widths are verified in captures.
        assertEquals(BookPaneSlot.START to BookPaneSlot.END, resolveBookPaneSlots(isRtl = false))
        assertEquals(BookPaneSlot.END to BookPaneSlot.START, resolveBookPaneSlots(isRtl = true))

        // Verify narrow 240dp book pane (168×225dp electric photo) separates all 6 production electric peg hit targets
        val electricCenters = electricKnobCentersPct()
        assertEquals(6, electricCenters.size)
        val safeHit = computeSafePegHitDp(electricCenters, stageWidthDp = 168f, stageHeightDp = 225f, preferredHitDp = 48f)
        for (i in 0 until electricCenters.lastIndex) {
            val (x0, y0) = electricCenters[i]
            val (x1, y1) = electricCenters[i + 1]
            val dist = kotlin.math.hypot(168f * (x0 - x1) / 100f, 225f * (y0 - y1) / 100f)
            assertTrue("Expected safeHit=$safeHit < neighborDist[$i]=$dist", safeHit < dist)
        }
    }

    @Test
    fun tuningCatalogGroupingCustomCrudAndDspProfileMatchSeed() {
        val candidates = listOf(
            File("../contracts/tunings_seed.json"),
            File("../../contracts/tunings_seed.json"),
            File("contracts/tunings_seed.json"),
        )
        val seedFile = candidates.first { it.exists() }
        val json = Json { ignoreUnknownKeys = true }
        val doc = json.decodeFromString<TuningsSeedDoc>(seedFile.readText(Charsets.UTF_8))
        assertEquals(10, doc.families.size)
        assertEquals(109, doc.presets.size)

        val store = TonusStore(null, FakeTonusAudioBackend(), Dispatchers.Unconfined, persistEnabled = false)
        store.presets = doc.presets

        assertEquals(TonusInstrumentKind.BASS, TonusInstrumentKind.fromPreset(doc.presets.first { it.id == "double-bass-standard" }))
        assertEquals(TonusInstrumentKind.UKULELE, TonusInstrumentKind.fromPreset(doc.presets.first { it.id == "violin-standard" }))
        assertEquals(TonusInstrumentKind.GUITAR, TonusInstrumentKind.fromPreset(doc.presets.first { it.id == "cello-standard" }))
        assertEquals(TonusInstrumentKind.CHROMATIC, TonusInstrumentKind.fromPreset(doc.presets.first { it.id == "chromatic" }))

        val g12 = doc.presets.first { it.id == "guitar-12-standard" }
        val groups = store.buildPresetChipGroups(g12)
        assertEquals(6, groups.size)
        assertTrue(groups.all { it.isPaired && it.items.size == 2 })
        assertEquals("E3", groups[0].items[0].text)
        assertEquals("E2", groups[0].items[1].text)

        val created = store.saveCustomTuning(
            CustomTuningDraft(
                name = "Test 12-Str",
                instrument = "guitar",
                pairedCourses = true,
                midis = listOf(52, 40, 57, 45, 62, 50, 67, 55, 59, 59, 64, 64),
            )
        ).getOrThrow()
        assertEquals("6x6", created.headstockType)
        assertEquals(created.id, store.selectedPresetId)
        val roundTripped = TonusCatalog.parsePersistedCustomTuning(
            TonusCatalog.serializeCustomTuning(created),
            doc.presets.map { it.id }.toSet(),
        )
        assertEquals(created.id, roundTripped?.id)
        assertEquals(12, roundTripped?.strings?.size)

        assertTrue(store.searchCatalogPresets("Test 12-Str").any { it.id == created.id })
        assertTrue(TonusCatalog.buildCustomTuning(null, " ", "guitar", false, listOf(40), doc.presets, emptyList()).isFailure)
    }
}
