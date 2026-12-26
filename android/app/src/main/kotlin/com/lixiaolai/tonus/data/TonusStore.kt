package com.lixiaolai.tonus.data

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.lixiaolai.tonus.core.PitchTrailSample
import com.lixiaolai.tonus.core.RhythmChordRef
import com.lixiaolai.tonus.core.RhythmPatternModel
import com.lixiaolai.tonus.core.SeedChordModel
import com.lixiaolai.tonus.core.TonusAccidentalKind
import com.lixiaolai.tonus.core.TonusBpmRef
import com.lixiaolai.tonus.core.TonusChordVoicing
import com.lixiaolai.tonus.core.TonusFrameSnapshot
import com.lixiaolai.tonus.core.TonusHeadstockStyle
import com.lixiaolai.tonus.core.TonusInstrumentKind
import com.lixiaolai.tonus.core.TonusKernelClient
import com.lixiaolai.tonus.core.TonusLang
import com.lixiaolai.tonus.core.TonusMaterialKind
import com.lixiaolai.tonus.core.TonusMetroVoice
import com.lixiaolai.tonus.core.TonusTemperamentKind
import com.lixiaolai.tonus.core.TonusThemeId
import com.lixiaolai.tonus.core.TonusTheoryBridge
import com.lixiaolai.tonus.core.TuningPresetModel
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * Thin reactive Compose store backed by `TonusKernelClient` (`cabi-bytes v1`) and
 * `TonusAudioBackend` (`AAudio`/Oboe). Persistence and action routines live in sibling files
 * so every store file stays strictly under the 500-LOC Spina ceiling.
 */
class TonusStore internal constructor(
    internal val context: Context?,
    internal val audioBackend: TonusAudioBackend = NativeTonusAudioBackend,
    mainDispatcher: CoroutineDispatcher = Dispatchers.Main.immediate,
    internal val persistEnabled: Boolean = true,
) {
    constructor(context: Context) : this(context, NativeTonusAudioBackend, Dispatchers.Main.immediate, true)

    internal val kernel = TonusKernelClient()
    internal val json = Json { ignoreUnknownKeys = true; encodeDefaults = true; prettyPrint = false }
    internal val scope = CoroutineScope(SupervisorJob() + mainDispatcher)
    internal val ioDispatcher = Dispatchers.IO.limitedParallelism(1)
    internal var pollJob: Job? = null
    internal var rhythmJob: Job? = null
    internal var nativeRhythmActive = false
    internal var prevInTuneForHaptic = false
    internal var trailSeq = 0L
    internal var fixtureLocked = false
    internal val i18nTables = mutableMapOf<TonusLang, JsonObject>()

    var initialRoute by mutableStateOf("tuner")
    var lang by mutableStateOf(TonusLang.EN)
    var themeId by mutableStateOf(TonusThemeId.EMERALD)
    var dynamicColor by mutableStateOf(false)
    var headstockStyle by mutableStateOf(TonusHeadstockStyle.ACOUSTIC)
    var stringMaterial by mutableStateOf(TonusMaterialKind.STEEL)
    var leftHanded by mutableStateOf(false)

    var presets by mutableStateOf<List<TuningPresetModel>>(emptyList())
    var chords by mutableStateOf<List<SeedChordModel>>(emptyList())
    var rhythms by mutableStateOf<List<RhythmPatternModel>>(emptyList())
    var rhythmChords by mutableStateOf<List<RhythmChordRef>>(emptyList())
    var rhythmProgressionLoop by mutableStateOf<List<String>>(emptyList())

    var selectedPresetId by mutableStateOf("guitar-standard")
    var selectedStringIndex by mutableIntStateOf(0)
    var autoMode by mutableStateOf(true)
    var tunedStrings by mutableStateOf<Set<String>>(emptySet())

    var a4Hz by mutableDoubleStateOf(440.0)
    var temperament by mutableStateOf(TonusTemperamentKind.EQUAL)
    var accidentalPref by mutableStateOf(TonusAccidentalKind.AUTO)
    var toleranceCents by mutableDoubleStateOf(4.0)
    var noiseGateRms by mutableDoubleStateOf(0.0040)
    var soundEnabled by mutableStateOf(true)
    var chimeBlankMs by mutableIntStateOf(900)
    var hapticsEnabled by mutableStateOf(true)
    var capoFret by mutableIntStateOf(0)

    var bpm by mutableDoubleStateOf(100.0)
    var timeSigNum by mutableIntStateOf(4)
    var timeSigDen by mutableIntStateOf(4)
    var compound68 by mutableStateOf(false)
    var bpmReference by mutableStateOf(TonusBpmRef.QUARTER)
    var subdivision by mutableIntStateOf(1)
    var metroVoice by mutableStateOf(TonusMetroVoice.WOOD)
    var swingBps by mutableIntStateOf(5000)
    var accents by mutableStateOf(listOf(2, 1, 1, 1))
    var trainerEnabled by mutableStateOf(false)
    var trainerTargetBpm by mutableDoubleStateOf(140.0)
    var trainerStepBpm by mutableDoubleStateOf(2.0)
    var trainerBarsPerStep by mutableIntStateOf(4)
    var metroRunning by mutableStateOf(false)
    var transportOwner by mutableStateOf(TonusTransportOwner.NONE)
    var metroBeatIndex by mutableIntStateOf(0)
    var metroBarCount by mutableLongStateOf(1L)

    var micActive by mutableStateOf(false)
    var frame by mutableStateOf(TonusFrameSnapshot.EMPTY)
    var trail by mutableStateOf<List<PitchTrailSample>>(emptyList())
    var audioErrorMessage by mutableStateOf<String?>(null)

    var chordCategory by mutableStateOf("all")
    var selectedChordId by mutableStateOf("C")
    var solvedVoicings by mutableStateOf<List<TonusChordVoicing>>(emptyList())
    var rhythmCategory by mutableStateOf("all")
    var selectedRhythmId by mutableStateOf("folk-island")
    var playingRhythmId by mutableStateOf<String?>(null)
    var rhythmPlaying by mutableStateOf(false)
    var rhythmActiveStep by mutableIntStateOf(-1)
    var fixtureBadge by mutableStateOf<String?>(null)

    val currentPreset: TuningPresetModel?
        get() = allCatalogPresets().firstOrNull { it.id == selectedPresetId } ?: presets.firstOrNull()

    val appName: String
        get() = i18nTables[lang]?.get("appName")?.jsonPrimitive?.content ?: "Tonus"

    init {
        kernel.open()
        if (context != null) {
            loadSeedsAndI18n()
            loadPersistedState()
        }
        recomputeChords()
    }

    fun t(section: String, key: String, fallback: String): String {
        val table = i18nTables[lang] ?: i18nTables[TonusLang.EN] ?: return fallback
        val secObj = table[section]?.jsonObject ?: return fallback
        return secObj[key]?.jsonPrimitive?.content ?: fallback
    }

    fun spelledNoteName(midi: Int): String {
        val isFlat = currentPreset?.accidentalContext == "flats"
        return TonusTheoryBridge.spellNote(midi, accidentalPref, isFlat)
    }

    internal fun stringMidis(): IntArray =
        currentPreset?.strings?.map { it.midi }?.toIntArray() ?: IntArray(0)

    internal fun currentInstrumentCode(): Int =
        TonusInstrumentKind.fromPreset(currentPreset).code

    internal fun clearTunerPitchState() {
        frame = TonusFrameSnapshot.EMPTY
        trail = emptyList()
        prevInTuneForHaptic = false
    }
}
