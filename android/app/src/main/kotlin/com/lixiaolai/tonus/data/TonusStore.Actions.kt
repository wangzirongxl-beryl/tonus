package com.lixiaolai.tonus.data

import android.content.Context
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import com.lixiaolai.tonus.core.PitchTrailSample
import com.lixiaolai.tonus.core.RhythmAttackKind
import com.lixiaolai.tonus.core.RhythmPatternModel
import com.lixiaolai.tonus.core.SeedChordModel
import com.lixiaolai.tonus.core.TonusChordVoicing
import com.lixiaolai.tonus.core.TonusFrameSnapshot
import com.lixiaolai.tonus.core.TonusRhythmSequencer
import com.lixiaolai.tonus.core.TonusSignalKind
import com.lixiaolai.tonus.core.TonusTheoryBridge
import com.lixiaolai.tonus.core.TuningStringDef
import kotlin.math.roundToLong
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

fun TonusStore.toggleMic() {
    if (micActive) {
        audioBackend.stopCapture()
        micActive = false
        clearTunerPitchState()
        if (!metroRunning && !rhythmPlaying) {
            if (audioBackend.isAvailable) audioBackend.stopAudio()
            pollJob?.cancel(); pollJob = null
        }
    } else {
        if (!ensureOutputEngine(includeStandaloneMetro = false)) { micActive = false; return }
        if (!audioBackend.startCapture()) {
            audioErrorMessage = audioBackend.lastError().ifEmpty { "Microphone capture failed" }
            micActive = false
            if (!metroRunning && !rhythmPlaying) {
                audioBackend.stopAudio(); pollJob?.cancel(); pollJob = null
            }
            return
        }
        audioErrorMessage = null; micActive = true; startPolling()
    }
}

fun TonusStore.toggleMetronome() {
    if (!metroRunning) {
        if (rhythmPlaying && !stopRhythmPlayback()) return
        if (!ensureOutputEngine(includeStandaloneMetro = false)) {
            metroRunning = false
            if (transportOwner == TonusTransportOwner.METRONOME) transportOwner = TonusTransportOwner.NONE
            return
        }
        transportOwner = TonusTransportOwner.METRONOME
        metroRunning = true
        syncEngine()
        if (!audioBackend.metroTransport(0)) {
            metroRunning = false
            transportOwner = TonusTransportOwner.NONE
            audioErrorMessage = audioBackend.lastError().ifEmpty { "Failed to start metronome" }
            if (!micActive && !rhythmPlaying) {
                audioBackend.stopAudio(); pollJob?.cancel(); pollJob = null
            }
        }
    } else {
        if (audioBackend.isAvailable && !audioBackend.metroTransport(1)) {
            audioErrorMessage = audioBackend.lastError().ifEmpty { "Failed to stop metronome" }
            return
        }
        metroRunning = false
        if (transportOwner == TonusTransportOwner.METRONOME) transportOwner = TonusTransportOwner.NONE
        if (!micActive && !rhythmPlaying) {
            if (audioBackend.isAvailable) audioBackend.stopAudio()
            pollJob?.cancel(); pollJob = null
        }
    }
}

fun TonusStore.resetMetronome() {
    if (transportOwner == TonusTransportOwner.RHYTHM || nativeRhythmActive) {
        if (!stopRhythmPlayback()) return
    }
    if (audioBackend.isAvailable && audioBackend.isRunning() && !audioBackend.metroTransport(2)) {
        audioErrorMessage = audioBackend.lastError().ifEmpty { "Failed to reset metronome" }
        return
    }
    metroRunning = false
    if (transportOwner == TonusTransportOwner.METRONOME) transportOwner = TonusTransportOwner.NONE
    metroBarCount = 1L; metroBeatIndex = 0
    if (!micActive && !rhythmPlaying) {
        if (audioBackend.isAvailable) audioBackend.stopAudio()
        pollJob?.cancel(); pollJob = null
    }
}

fun TonusStore.tapTempo() {
    if (transportOwner == TonusTransportOwner.RHYTHM || nativeRhythmActive) return
    if (audioBackend.isAvailable) audioBackend.metroTransport(3)
}

fun TonusStore.pluckString(def: TuningStringDef, index: Int) {
    selectedStringIndex = index; autoMode = false
    if (ensureOutputEngine()) audioBackend.triggerPluck(def.midi, stringMaterial.code) else saveState()
    triggerHaptic()
}

fun TonusStore.defaultOpenMidis(): IntArray =
    if (currentPreset?.instrument == "ukulele") {
        if (currentPreset?.id == "ukulele-low-g") intArrayOf(55, 60, 64, 69) else intArrayOf(67, 60, 64, 69)
    } else {
        intArrayOf(40, 45, 50, 55, 59, 64)
    }

fun TonusStore.recomputeChords() {
    val chord = chords.firstOrNull { it.id == selectedChordId } ?: chords.firstOrNull() ?: return
    val midis = stringMidis().takeIf { it.size in 4..8 } ?: defaultOpenMidis()
    solvedVoicings = TonusTheoryBridge.solveChords(chord, capoFret, midis)
}

fun TonusStore.strumSolvedVoicing(voicing: TonusChordVoicing) {
    triggerHaptic()
    if (!ensureOutputEngine()) return
    val base = stringMidis().takeIf { it.size == voicing.frets.size } ?: defaultOpenMidis()
    val midis = voicing.frets.mapIndexedNotNull { idx, fret ->
        if (idx < base.size && fret >= 0) base[idx] + fret else null
    }.toIntArray()
    if (midis.isEmpty()) return
    audioBackend.triggerChord(midis, 0, 0.86f, 20f, stringMaterial.code, true)
}

fun TonusStore.strumChord(chord: SeedChordModel) {
    selectedChordId = chord.id; recomputeChords(); triggerHaptic()
    if (!ensureOutputEngine()) return
    val base = stringMidis().takeIf { it.size in 4..8 } ?: defaultOpenMidis()
    if (chord.frets.size != base.size) { solvedVoicings.firstOrNull()?.let { strumSolvedVoicing(it) }; return }
    val midis = chord.frets.mapIndexedNotNull { idx, fret ->
        if (idx < base.size && fret >= 0) base[idx] + fret else null
    }.toIntArray()
    if (midis.isEmpty()) return
    audioBackend.triggerChord(midis, 0, 0.86f, 20f, stringMaterial.code, true)
}

fun TonusStore.toggleRhythmPlayback(pattern: RhythmPatternModel) {
    if (rhythmPlaying && playingRhythmId == pattern.id) { stopRhythmPlayback(); return }
    if (pattern.steps.isEmpty()) { stopRhythmPlayback(); return }
    if (!ensureOutputEngine(includeStandaloneMetro = false)) {
        rhythmPlaying = false; playingRhythmId = null; rhythmActiveStep = -1
        if (transportOwner == TonusTransportOwner.RHYTHM) transportOwner = TonusTransportOwner.NONE
        return
    }
    if (metroRunning) {
        if (audioBackend.isAvailable && !audioBackend.metroTransport(1)) {
            audioErrorMessage = audioBackend.lastError().ifEmpty { "Failed to stop metronome" }; return
        }
        metroRunning = false
    }
    if (nativeRhythmActive) {
        if (audioBackend.isAvailable && !audioBackend.trainerTransport(1)) {
            audioErrorMessage = audioBackend.lastError().ifEmpty { "Failed to stop rhythm drill" }; return
        }
        nativeRhythmActive = false
    }
    selectedRhythmId = pattern.id; playingRhythmId = pattern.id; rhythmPlaying = true; transportOwner = TonusTransportOwner.RHYTHM
    rhythmJob?.cancel(); rhythmJob = null

    val progression = TonusRhythmSequencer.resolveProgression(rhythmChords, rhythmProgressionLoop)
    val corePatternIdx = TonusRhythmSequencer.seedPatternIndex(pattern.id)
    if (corePatternIdx != null) {
        val beatsPerBar = TonusRhythmSequencer.beatsPerBar(pattern)
        val slots = TonusRhythmSequencer.buildTrainerSlots(progression, beatsPerBar)
        if (audioBackend.configureTrainer(
                1, corePatternIdx, slots.size, beatsPerBar, 0, 100, 0, stringMaterial.code,
                false, (pattern.bpm.coerceIn(20.0, 300.0) * 1000.0).toInt(), false, 4, 120_000, 4_000,
                pattern.swingBps.coerceIn(5000, 7500), slots,
            )) {
            nativeRhythmActive = true
            if (!audioBackend.trainerTransport(0)) {
                nativeRhythmActive = false; rhythmPlaying = false; playingRhythmId = null; rhythmActiveStep = -1
                transportOwner = TonusTransportOwner.NONE
                audioErrorMessage = audioBackend.lastError().ifEmpty { "Failed to start rhythm drill" }
                if (!micActive && !metroRunning) { audioBackend.stopAudio(); pollJob?.cancel(); pollJob = null }
                return
            }
            startPolling(); return
        }
    }

    rhythmJob = scope.launch {
        var barIdx = 0; var cumulativeMs = 0.0
        val startWallMs = System.nanoTime() / 1_000_000.0
        while (isActive && rhythmPlaying) {
            val barEvents = TonusRhythmSequencer.buildBarEvents(pattern, progression, barIdx, cumulativeMs)
            for (ev in barEvents) {
                if (!isActive || !rhythmPlaying) break
                rhythmActiveStep = ev.stepIndex
                if (audioBackend.isAvailable && audioBackend.isRunning()) {
                    when (ev.attackKind) {
                        RhythmAttackKind.NONE -> Unit
                        RhythmAttackKind.CHUCK -> audioBackend.triggerChuck()
                        RhythmAttackKind.STRUM_DOWN -> audioBackend.triggerChord(ev.targetMidis.toIntArray(), 0, if (ev.accent) 0.90f else 0.74f, 18f, stringMaterial.code, true)
                        RhythmAttackKind.STRUM_UP -> audioBackend.triggerChord(ev.chordMidi.toIntArray(), 1, if (ev.accent) 0.84f else 0.66f, 16f, stringMaterial.code, true)
                        RhythmAttackKind.PLUCK -> ev.targetMidis.forEach { audioBackend.triggerPluck(it, stringMaterial.code) }
                    }
                }
                cumulativeMs += ev.durationMs
                delay(((startWallMs + cumulativeMs) - System.nanoTime() / 1_000_000.0).roundToLong().coerceAtLeast(1L))
            }
            barIdx += 1
        }
    }
}

internal fun TonusStore.stopRhythmPlayback(): Boolean {
    if (nativeRhythmActive) {
        if (audioBackend.isAvailable && !audioBackend.trainerTransport(1)) {
            audioErrorMessage = audioBackend.lastError().ifEmpty { "Failed to stop rhythm drill" }; return false
        }
        nativeRhythmActive = false
    } else if (audioBackend.isAvailable && audioBackend.isRunning()) {
        audioBackend.stopStrings(25f)
    }
    rhythmPlaying = false; playingRhythmId = null; rhythmActiveStep = -1; rhythmJob?.cancel(); rhythmJob = null
    if (transportOwner == TonusTransportOwner.RHYTHM) transportOwner = TonusTransportOwner.NONE
    if (!micActive && !metroRunning) {
        if (audioBackend.isAvailable) audioBackend.stopAudio()
        pollJob?.cancel(); pollJob = null
    }
    return true
}

fun TonusStore.triggerHaptic() {
    val ctx = context ?: return
    if (!hapticsEnabled) return
    runCatching {
        val vib = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            (ctx.getSystemService(Context.VIBRATOR_MANAGER_SERVICE) as? VibratorManager)?.defaultVibrator
        } else {
            @Suppress("DEPRECATION")
            ctx.getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) vib?.vibrate(VibrationEffect.createPredefined(VibrationEffect.EFFECT_CLICK))
        else vib?.vibrate(VibrationEffect.createOneShot(18L, VibrationEffect.DEFAULT_AMPLITUDE))
    }
}

internal fun TonusStore.reconcileHardwareState(): Boolean {
    if (fixtureLocked || !audioBackend.isAvailable) return false
    if (!audioBackend.isRunning() && (micActive || metroRunning || rhythmPlaying)) {
        micActive = false; metroRunning = false; rhythmPlaying = false; playingRhythmId = null; nativeRhythmActive = false
        rhythmActiveStep = -1; rhythmJob?.cancel(); rhythmJob = null
        transportOwner = TonusTransportOwner.NONE; clearTunerPitchState()
        audioErrorMessage = audioBackend.lastError().ifEmpty { "Audio device disconnected" }
        audioBackend.stopAudio(); pollJob?.cancel(); pollJob = null
        return true
    }
    if (micActive && !audioBackend.isCaptureRunning()) {
        micActive = false; clearTunerPitchState(); audioErrorMessage = "Microphone disconnected"
        audioBackend.stopCapture()
        if (!metroRunning && !rhythmPlaying) { audioBackend.stopAudio(); pollJob?.cancel(); pollJob = null }
        return true
    }
    return false
}

internal fun TonusStore.processPollSnapshot(snap: TonusFrameSnapshot, trainerFrame: IntArray? = null) {
    if (fixtureLocked) return
    if (reconcileHardwareState() && !metroRunning && !rhythmPlaying) return
    metroBeatIndex = snap.metroBeatIndex; metroBarCount = snap.metroBarCount
    if (nativeRhythmActive && trainerFrame != null && trainerFrame.size >= 9 && trainerFrame[0] != 0) {
        rhythmActiveStep = trainerFrame[8]
    }
    if (!micActive) { clearTunerPitchState(); return }
    frame = snap
    if (snap.signalState == TonusSignalKind.PITCH && snap.frequencyHz > 0f) {
        trailSeq += 1
        trail = (trail + PitchTrailSample(trailSeq, snap.cents, snap.inTune)).takeLast(40)
        if (snap.inTune && !prevInTuneForHaptic) {
            triggerHaptic()
            currentPreset?.let { preset ->
                if (snap.matchedStringIndex in preset.strings.indices) {
                    tunedStrings = tunedStrings + preset.strings[snap.matchedStringIndex].id
                }
            }
        }
        prevInTuneForHaptic = snap.inTune
    } else {
        prevInTuneForHaptic = false
    }
}

internal fun TonusStore.startPolling() {
    pollJob?.cancel()
    pollJob = scope.launch {
        while (isActive) {
            if (audioBackend.isAvailable) {
                if (reconcileHardwareState() && !audioBackend.isRunning()) break
                if (audioBackend.isRunning()) {
                    val snap = TonusFrameSnapshot.fromDoubleArray(audioBackend.readSnapshot())
                    val tf = if (nativeRhythmActive) audioBackend.readTrainerFrame() else null
                    processPollSnapshot(snap, tf)
                }
            }
            delay(16L)
        }
    }
}

fun TonusStore.dispose() {
    pollJob?.cancel(); rhythmJob?.cancel()
    if (audioBackend.isAvailable) audioBackend.stopAudio(); kernel.close()
    scope.cancel()
}
