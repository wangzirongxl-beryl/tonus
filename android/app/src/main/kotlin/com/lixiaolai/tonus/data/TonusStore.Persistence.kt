package com.lixiaolai.tonus.data

import android.content.Context
import android.content.Intent
import android.media.AudioDeviceInfo
import android.media.AudioManager
import com.lixiaolai.tonus.core.ChordsSeedDoc
import com.lixiaolai.tonus.core.PitchTrailSample
import com.lixiaolai.tonus.core.RhythmsSeedDoc
import com.lixiaolai.tonus.core.TonusAccidentalKind
import com.lixiaolai.tonus.core.TonusBpmRef
import com.lixiaolai.tonus.core.TonusDirectionKind
import com.lixiaolai.tonus.core.TonusFrameSnapshot
import com.lixiaolai.tonus.core.TonusHeadstockStyle
import com.lixiaolai.tonus.core.TonusLang
import com.lixiaolai.tonus.core.TonusMaterialKind
import com.lixiaolai.tonus.core.TonusPersistedState
import com.lixiaolai.tonus.core.TonusSignalKind
import com.lixiaolai.tonus.core.TonusTemperamentKind
import com.lixiaolai.tonus.core.TonusThemeId
import com.lixiaolai.tonus.core.TonusTheoryBridge
import com.lixiaolai.tonus.core.TuningsSeedDoc
import java.io.File
import kotlin.math.sin
import kotlinx.coroutines.launch
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.jsonObject

private fun TonusStore.readAsset(path: String): String =
    requireNotNull(context).assets.open(path).bufferedReader(Charsets.UTF_8).use { it.readText() }

internal fun TonusStore.loadSeedsAndI18n() {
    runCatching {
        val tDoc = json.decodeFromString<TuningsSeedDoc>(readAsset("tunings_seed.json"))
        presets = loadCatalogSeed(tDoc)
    }
    runCatching {
        val cDoc = json.decodeFromString<ChordsSeedDoc>(readAsset("chords_seed.json"))
        chords = cDoc.chords
    }
    runCatching {
        val rDoc = json.decodeFromString<RhythmsSeedDoc>(readAsset("rhythms_seed.json"))
        rhythms = rDoc.patterns
        rhythmChords = rDoc.effectiveChords
        rhythmProgressionLoop = rDoc.progressionLoop
    }
    for (lg in TonusLang.entries) {
        runCatching {
            i18nTables[lg] = json.parseToJsonElement(readAsset("i18n/${lg.code}.json")).jsonObject
        }
    }
}

private fun TonusStore.stateFile(): File? = context?.let { File(it.filesDir, "state_v1.json") }

internal fun TonusStore.loadPersistedState() {
    val file = stateFile() ?: return
    if (!file.exists()) return
    runCatching {
        val raw = file.readText(Charsets.UTF_8)
        val migrated = TonusTheoryBridge.migrateStoreJson(raw) ?: return
        val s = json.decodeFromString<TonusPersistedState>(migrated)
        lang = TonusLang.fromCode(s.lang)
        themeId = TonusThemeId.fromId(s.theme)
        dynamicColor = s.dynamicColor
        headstockStyle = TonusHeadstockStyle.fromId(s.headstockStyle)
        stringMaterial = TonusMaterialKind.fromId(s.stringMaterial)
        leftHanded = s.leftHanded
        selectedPresetId = s.presetId
        a4Hz = s.a4Hz.coerceIn(415.0, 466.0)
        temperament = TonusTemperamentKind.fromId(s.temperament)
        accidentalPref = TonusAccidentalKind.fromId(s.accidentalPref)
        toleranceCents = s.toleranceCents.coerceIn(2.0, 6.0)
        soundEnabled = s.soundEnabled
        chimeBlankMs = s.chimeBlankMs.coerceIn(0, 1800)
        hapticsEnabled = s.hapticsEnabled
        capoFret = s.capoFret.coerceIn(0, 7)
        bpm = s.bpm.coerceIn(20.0, 300.0)
        trainerEnabled = s.trainerEnabled; restoreCatalogCustomTunings(s.customTunings); tunedStrings = s.tunedStrings.toSet()
        if (kernel.isOpen) {
            kernel.dispatch("{\"op\":\"set_capo_fret\",\"capo_fret\":$capoFret}")
        }
    }.onFailure { err ->
        audioErrorMessage = err.message
    }
}

fun TonusStore.saveState() {
    if (fixtureLocked || !persistEnabled) return
    val file = stateFile() ?: return
    runCatching {
        val doc = TonusPersistedState(
            schemaVersion = 1,
            lang = lang.code,
            theme = themeId.id,
            dynamicColor = dynamicColor,
            headstockStyle = headstockStyle.id,
            stringMaterial = stringMaterial.id,
            leftHanded = leftHanded,
            presetId = selectedPresetId,
            a4Hz = a4Hz,
            temperament = temperament.id,
            accidentalPref = accidentalPref.id,
            toleranceCents = toleranceCents,
            soundEnabled = soundEnabled,
            chimeBlankMs = chimeBlankMs,
            hapticsEnabled = hapticsEnabled,
            capoFret = capoFret,
            bpm = bpm,
            trainerEnabled = trainerEnabled,
            tunedStrings = tunedStrings.toList().sorted(),
            customTunings = serializedCustomTunings(),
        )
        val payload = json.encodeToString(doc)
        scope.launch(ioDispatcher) {
            synchronized(saveFileLock) {
                runCatching {
                    val parent = file.parentFile ?: return@runCatching
                    parent.mkdirs()
                    val tmp = File.createTempFile("state_v1_", ".tmp", parent)
                    try {
                        tmp.writeText(payload, Charsets.UTF_8)
                        val opts = arrayOf(java.nio.file.StandardCopyOption.REPLACE_EXISTING, java.nio.file.StandardCopyOption.ATOMIC_MOVE)
                        try { java.nio.file.Files.move(tmp.toPath(), file.toPath(), *opts) }
                        catch (_: java.nio.file.AtomicMoveNotSupportedException) { java.nio.file.Files.move(tmp.toPath(), file.toPath(), java.nio.file.StandardCopyOption.REPLACE_EXISTING) }
                    } catch (e: Throwable) { tmp.delete(); throw e }
                }
            }
        }
    }
}

private val saveFileLock = Any()

internal fun TonusStore.routeIsSpeaker(): Boolean {
    val am = context?.getSystemService(Context.AUDIO_SERVICE) as? AudioManager ?: return true
    return am.getDevices(AudioManager.GET_DEVICES_OUTPUTS).none { it.type == AudioDeviceInfo.TYPE_WIRED_HEADSET || it.type == AudioDeviceInfo.TYPE_WIRED_HEADPHONES || it.type == AudioDeviceInfo.TYPE_USB_HEADSET || it.type == AudioDeviceInfo.TYPE_BLUETOOTH_A2DP || (android.os.Build.VERSION.SDK_INT >= 31 && it.type == AudioDeviceInfo.TYPE_BLE_HEADSET) }
}

fun TonusStore.syncEngine(includeStandaloneMetro: Boolean = true) {
    if (audioBackend.isAvailable && audioBackend.isRunning()) {
        audioBackend.updateRuntime(
            a4MilliHz = (a4Hz * 1000.0).toInt(),
            tolCentiCents = (toleranceCents * 100.0).toInt(),
            chimeBlankMs = chimeBlankMs,
            noiseGateRms = noiseGateRms.toFloat(),
            manualStringIndex = if (autoMode) -1 else selectedStringIndex,
            instrument = currentInstrumentCode(),
            material = stringMaterial.code,
            temperament = temperament.code,
            accidentalPref = accidentalPref.code,
            soundEnabled = soundEnabled,
            routeIsSpeaker = routeIsSpeaker(),
            stringMidis = stringMidis(),
        )
        if (includeStandaloneMetro && transportOwner != TonusTransportOwner.RHYTHM && !nativeRhythmActive) {
            audioBackend.configureMetronome(
                bpmMilli = (bpm * 1000.0).toInt(),
                timeSigNum = timeSigNum,
                timeSigDen = timeSigDen,
                compound68 = compound68,
                bpmReference = bpmReference.code,
                subdivision = subdivision,
                voice = metroVoice.code,
                swingBps = swingBps,
                accents = accents.map { it.toByte() }.toByteArray(),
                trainerEnabled = trainerEnabled,
                trainerBarsPerStep = trainerBarsPerStep,
                trainerTargetBpmMilli = (trainerTargetBpm * 1000.0).toInt(),
                trainerStepBpmMilli = (trainerStepBpm * 1000.0).toInt(),
            )
        }
    }
    saveState()
}

internal fun TonusStore.ensureOutputEngine(includeStandaloneMetro: Boolean = true): Boolean {
    if (!audioBackend.isAvailable) {
        audioErrorMessage = "Native audio engine unavailable"
        return false
    }
    if (audioBackend.isRunning()) {
        audioErrorMessage = null
        syncEngine(includeStandaloneMetro = includeStandaloneMetro)
        if (pollJob?.isActive != true) startPolling()
        return true
    }
    val ok = audioBackend.startOutputAudio(
        a4MilliHz = (a4Hz * 1000.0).toInt(),
        tolCentiCents = (toleranceCents * 100.0).toInt(),
        chimeBlankMs = chimeBlankMs,
        noiseGateRms = noiseGateRms.toFloat(),
        manualStringIndex = if (autoMode) -1 else selectedStringIndex,
        instrument = currentInstrumentCode(),
        material = stringMaterial.code,
        temperament = temperament.code,
        accidentalPref = accidentalPref.code,
        soundEnabled = soundEnabled,
        routeIsSpeaker = routeIsSpeaker(),
        stringMidis = stringMidis(),
    )
    if (!ok) {
        audioErrorMessage = audioBackend.lastError().ifEmpty { "AAudio output start failed" }
        return false
    }
    audioErrorMessage = null
    syncEngine(includeStandaloneMetro = includeStandaloneMetro)
    startPolling()
    return true
}

fun TonusStore.applyIntent(intent: Intent?) {
    if (intent == null) return
    intent.getStringExtra("tab")?.let { initialRoute = it.lowercase() }
    intent.getStringExtra("theme")?.let { themeId = TonusThemeId.fromId(it) }
    intent.getStringExtra("lang")?.let { lang = TonusLang.fromCode(it) }
    intent.getStringExtra("headstock")?.let { headstockStyle = TonusHeadstockStyle.fromId(it) }
    if (intent.hasExtra("dynamic_color")) {
        dynamicColor = intent.getBooleanExtra("dynamic_color", false)
    }
    val fixture = intent.getStringExtra("fixture") ?: return
    val known = setOf("active_pitch_lock", "bass_b0_lock", "metronome_mid_beat_trainer_on", "chord_capo_base_fret", "rhythm_playback", "settings_toggles_on")
    if (fixture !in known) return
    fixtureLocked = true; fixtureBadge = fixture
    when (fixture) {
        "active_pitch_lock" -> {
            initialRoute = "tuner"; micActive = true
            tunedStrings = setOf("E2", "A2")
            selectedStringIndex = 2
            frame = TonusFrameSnapshot(
                frameIndex = 128L, frequencyHz = 146.832f, targetFrequencyHz = 146.832f,
                cents = 0.4f, confidence = 0.99f, rms = 0.24f, db = -12.4f,
                detectedMidi = 50, matchedStringIndex = 2,
                signalState = TonusSignalKind.PITCH, direction = TonusDirectionKind.PERFECT, inTune = true,
            )
            trail = (-28 until 0).map { i ->
                val c = if (i > -8) 0.3f else ((-i) * 0.6 * sin(i * 0.4)).toFloat()
                PitchTrailSample(id = (i + 100).toLong(), cents = c, inTune = i > -8)
            }
        }
        "bass_b0_lock" -> {
            initialRoute = "tuner"; micActive = true
            selectedPresetId = "bass-5-standard"
            headstockStyle = TonusHeadstockStyle.ELECTRIC
            selectedStringIndex = 0
            frame = TonusFrameSnapshot(
                frameIndex = 240L, frequencyHz = 30.868f, targetFrequencyHz = 30.868f,
                cents = -0.3f, confidence = 0.96f, rms = 0.19f, db = -14.1f,
                detectedMidi = 23, matchedStringIndex = 0,
                signalState = TonusSignalKind.PITCH, direction = TonusDirectionKind.PERFECT, inTune = true,
            )
            trail = (-24 until 0).map { i -> PitchTrailSample(id = (i + 200).toLong(), cents = if (i > -6) -0.3f else (i * 0.4f), inTune = i > -6) }
        }
        "metronome_mid_beat_trainer_on" -> {
            initialRoute = "metronome"; timeSigNum = 6; timeSigDen = 8; compound68 = true
            bpmReference = TonusBpmRef.DOTTED_QUARTER; bpm = 72.0; trainerEnabled = true; trainerTargetBpm = 112.0; swingBps = 5800
            metroRunning = true; metroBeatIndex = 1; metroBarCount = 7L
        }
        "chord_capo_base_fret" -> { initialRoute = "chords"; capoFret = 2; selectedChordId = "Bm"; recomputeChords() }
        "rhythm_playback" -> { initialRoute = "rhythms"; selectedRhythmId = "pick-68-ballad"; playingRhythmId = "pick-68-ballad"; rhythmPlaying = true; rhythmActiveStep = 3 }
        "settings_toggles_on" -> {
            initialRoute = "settings"; temperament = TonusTemperamentKind.SWEETENED
            soundEnabled = true; hapticsEnabled = true; leftHanded = true; trainerEnabled = true
            headstockStyle = TonusHeadstockStyle.CLASSICAL; themeId = TonusThemeId.AMBER; chimeBlankMs = 900
        }
    }
}
