package com.lixiaolai.tonus.data

import com.lixiaolai.tonus.core.TonusNative
import com.lixiaolai.tonus.core.TrainerSlotSpec

enum class TonusTransportOwner { NONE, METRONOME, RHYTHM }

interface TonusAudioBackend {
    val isAvailable: Boolean
    fun isRunning(): Boolean
    fun isCaptureRunning(): Boolean
    fun lastError(): String
    fun startOutputAudio(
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
    ): Boolean
    fun startCapture(): Boolean
    fun stopCapture()
    fun stopAudio()
    fun updateRuntime(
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
    )
    fun configureMetronome(
        bpmMilli: Int,
        timeSigNum: Int,
        timeSigDen: Int,
        compound68: Boolean,
        bpmReference: Int,
        subdivision: Int,
        voice: Int,
        swingBps: Int,
        accents: ByteArray,
        trainerEnabled: Boolean,
        trainerBarsPerStep: Int,
        trainerTargetBpmMilli: Int,
        trainerStepBpmMilli: Int,
    )
    fun metroTransport(cmd: Int): Boolean
    fun triggerPluck(midiOrFreqMilliHz: Int, material: Int)
    fun triggerChuck()
    fun triggerChord(
        midis: IntArray,
        direction: Int,
        velocity: Float,
        spreadMs: Float,
        material: Int,
        dampPrev: Boolean,
    )
    fun stopStrings(fadeMs: Float)
    fun configureTrainer(
        mode: Int,
        patternIndex: Int,
        chordCount: Int,
        beatsPerChord: Int,
        countInBars: Int,
        speedPct: Int,
        clickMix: Int,
        material: Int,
        micCheckEnabled: Boolean,
        baseBpmMilli: Int,
        rampEnabled: Boolean,
        rampBarsPerStep: Int,
        rampTargetBpmMilli: Int,
        rampStepBpmMilli: Int,
        swingBps: Int,
        slots: List<TrainerSlotSpec>,
    ): Boolean
    fun trainerTransport(cmd: Int): Boolean
    fun readTrainerFrame(): IntArray
    fun readSnapshot(): DoubleArray
}

internal object NativeTonusAudioBackend : TonusAudioBackend {
    override val isAvailable: Boolean get() = TonusNative.isAvailable
    override fun isRunning(): Boolean = TonusNative.isRunning()
    override fun isCaptureRunning(): Boolean = TonusNative.isCaptureRunning()
    override fun lastError(): String = TonusNative.lastError()

    override fun startOutputAudio(
        a4MilliHz: Int, tolCentiCents: Int, chimeBlankMs: Int, noiseGateRms: Float,
        manualStringIndex: Int, instrument: Int, material: Int, temperament: Int,
        accidentalPref: Int, soundEnabled: Boolean, routeIsSpeaker: Boolean, stringMidis: IntArray,
    ): Boolean = TonusNative.startOutputAudio(
        a4MilliHz, tolCentiCents, chimeBlankMs, noiseGateRms, manualStringIndex,
        instrument, material, temperament, accidentalPref, soundEnabled, routeIsSpeaker, stringMidis,
    )

    override fun startCapture(): Boolean = TonusNative.startCapture()
    override fun stopCapture() = TonusNative.stopCapture()
    override fun stopAudio() = TonusNative.stopAudio()

    override fun updateRuntime(
        a4MilliHz: Int, tolCentiCents: Int, chimeBlankMs: Int, noiseGateRms: Float,
        manualStringIndex: Int, instrument: Int, material: Int, temperament: Int,
        accidentalPref: Int, soundEnabled: Boolean, routeIsSpeaker: Boolean, stringMidis: IntArray,
    ) = TonusNative.updateRuntime(
        a4MilliHz, tolCentiCents, chimeBlankMs, noiseGateRms, manualStringIndex,
        instrument, material, temperament, accidentalPref, soundEnabled, routeIsSpeaker, stringMidis,
    )

    override fun configureMetronome(
        bpmMilli: Int, timeSigNum: Int, timeSigDen: Int, compound68: Boolean,
        bpmReference: Int, subdivision: Int, voice: Int, swingBps: Int,
        accents: ByteArray, trainerEnabled: Boolean, trainerBarsPerStep: Int,
        trainerTargetBpmMilli: Int, trainerStepBpmMilli: Int,
    ) = TonusNative.configureMetronome(
        bpmMilli, timeSigNum, timeSigDen, compound68, bpmReference, subdivision,
        voice, swingBps, accents, trainerEnabled, trainerBarsPerStep, trainerTargetBpmMilli, trainerStepBpmMilli,
    )

    override fun metroTransport(cmd: Int): Boolean = TonusNative.metroTransport(cmd)
    override fun triggerPluck(midiOrFreqMilliHz: Int, material: Int) = TonusNative.triggerPluck(midiOrFreqMilliHz, material)
    override fun triggerChuck() = TonusNative.triggerChuck()
    override fun triggerChord(
        midis: IntArray, direction: Int, velocity: Float, spreadMs: Float, material: Int, dampPrev: Boolean,
    ) = TonusNative.triggerChord(midis, direction, velocity, spreadMs, material, dampPrev)

    override fun stopStrings(fadeMs: Float) = TonusNative.stopStrings(fadeMs)

    override fun configureTrainer(
        mode: Int, patternIndex: Int, chordCount: Int, beatsPerChord: Int, countInBars: Int,
        speedPct: Int, clickMix: Int, material: Int, micCheckEnabled: Boolean, baseBpmMilli: Int,
        rampEnabled: Boolean, rampBarsPerStep: Int, rampTargetBpmMilli: Int, rampStepBpmMilli: Int,
        swingBps: Int, slots: List<TrainerSlotSpec>,
    ): Boolean {
        val midisFlat = IntArray(8 * 8)
        val fretsFlat = IntArray(8 * 8) { -1 }
        val ns = IntArray(8) { 6 }
        val rootPcs = IntArray(8)
        val bassPcs = IntArray(8) { -1 }
        val pb = IntArray(8)
        val ab = IntArray(8)
        val low = IntArray(8)
        val beats = IntArray(8)
        for (i in 0 until minOf(8, slots.size)) {
            val s = slots[i]
            for (k in 0 until 8) {
                midisFlat[i * 8 + k] = s.openMidis.getOrElse(k) { 0 }
                fretsFlat[i * 8 + k] = s.frets.getOrElse(k) { -1 }
            }
            ns[i] = s.numStrings
            rootPcs[i] = s.rootPc
            bassPcs[i] = s.bassPc
            pb[i] = s.primaryBassString
            ab[i] = s.altBassString
            low[i] = s.lowestBassString
            beats[i] = s.beats
        }
        return TonusNative.configureTrainer(
            mode, patternIndex, chordCount, beatsPerChord, countInBars, speedPct, clickMix, material,
            micCheckEnabled, baseBpmMilli, rampEnabled, rampBarsPerStep, rampTargetBpmMilli, rampStepBpmMilli,
            swingBps, midisFlat, fretsFlat, ns, rootPcs, bassPcs, pb, ab, low, beats,
        )
    }

    override fun trainerTransport(cmd: Int): Boolean = TonusNative.trainerTransport(cmd)
    override fun readTrainerFrame(): IntArray = TonusNative.readTrainerFrame()
    override fun readSnapshot(): DoubleArray = TonusNative.readSnapshot()
}
