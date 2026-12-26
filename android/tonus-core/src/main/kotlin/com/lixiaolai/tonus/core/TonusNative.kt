package com.lixiaolai.tonus.core

/**
 * JNI facade over `libtonus_oboe.so` (which links Rust `libtonus_ffi.a` directly).
 * Zero JVM/JNI calls ever happen on the AAudio real-time audio callback threads.
 */
object TonusNative {
    @Volatile
    private var loaded: Boolean = false

    val isAvailable: Boolean
        get() = loaded

    init {
        loaded = try {
            System.loadLibrary("tonus_oboe")
            true
        } catch (_: UnsatisfiedLinkError) {
            false
        }
    }

    @JvmStatic external fun abiVersion(): Int
    @JvmStatic external fun startAudio(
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
    @JvmStatic external fun startOutputAudio(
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
    @JvmStatic external fun startCapture(): Boolean
    @JvmStatic external fun stopCapture()
    @JvmStatic external fun isCaptureRunning(): Boolean
    @JvmStatic external fun stopAudio()
    @JvmStatic external fun isRunning(): Boolean
    @JvmStatic external fun lastError(): String
    @JvmStatic external fun updateRuntime(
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
    @JvmStatic external fun configureMetronome(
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
    @JvmStatic external fun metroTransport(cmd: Int): Boolean
    @JvmStatic external fun triggerPluck(midiOrFreqMilliHz: Int, material: Int)
    @JvmStatic external fun triggerChuck()
    @JvmStatic external fun triggerChord(
        midis: IntArray,
        direction: Int,
        velocity: Float,
        spreadMs: Float,
        material: Int,
        dampPrev: Boolean,
    )
    @JvmStatic external fun stopStrings(fadeMs: Float)
    @JvmStatic external fun configureTrainer(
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
        slotMidisFlat: IntArray,
        slotFretsFlat: IntArray,
        slotNumStrings: IntArray,
        slotRootPcs: IntArray,
        slotBassPcs: IntArray,
        slotPrimaryBass: IntArray,
        slotAltBass: IntArray,
        slotLowestBass: IntArray,
        slotBeats: IntArray,
    ): Boolean
    @JvmStatic external fun trainerTransport(cmd: Int): Boolean
    @JvmStatic external fun readTrainerFrame(): IntArray
    @JvmStatic external fun readSnapshot(): DoubleArray
    @JvmStatic external fun spellNote(
        midi: Int,
        keySigFifths: Int,
        accidentalPref: Int,
        tuningIsFlat: Boolean,
    ): String
    @JvmStatic external fun solveChordsFlat(
        rootPc: Int,
        quality: Int,
        capoFret: Int,
        maxStretch: Int,
        openMidis: IntArray,
    ): IntArray
    @JvmStatic external fun migrateStoreJson(inJson: String): String
    @JvmStatic external fun loadSampleBank(bytes: ByteArray, material: Int): Boolean
    @JvmStatic external fun hasSampleBank(material: Int): Boolean
    @JvmStatic external fun setMix(guitarGain: Float, metroGain: Float, chimeGain: Float): Boolean
    @JvmStatic external fun triggerStringPluck(midi: Int, stringIndex: Int, velocity: Float, material: Int)
    @JvmStatic external fun metroConfigureAdvanced(
        enabled: Boolean,
        beatCount: Int,
        beatWeights: ByteArray,
        beatSubdivisions: ByteArray,
        beatSubMasks: ByteArray,
        beatAccents: ByteArray,
        subAccentLevel: Int,
        polyEnabled: Boolean,
        polyPulses: Int,
        polySpanBeats: Int,
        polyVoice: Int,
        gapPlayBars: Int,
        gapMuteBars: Int,
    ): Boolean
    @JvmStatic external fun getDebugInfo(): DoubleArray
    @JvmStatic external fun queryChordsFlat(instrument: Int, rootPc: Int, quality: Int, bassPc: Int): IntArray
    @JvmStatic external fun patternCount(): Int
    @JvmStatic external fun getPatternIdAndTitle(index: Int): String
    @JvmStatic external fun progressionJson(): String
    @JvmStatic external fun capoSetDetectMode(enabled: Boolean): Boolean
    @JvmStatic external fun capoGetEstimate(): IntArray
    @JvmStatic external fun capoReset(): Boolean
}
