using System.Text.Json;
using System.Text.Json.Serialization;
using Spina.Generated;

namespace Tonus.App;

public sealed class LocalizedText
{
    [JsonPropertyName("zh")] public string Zh { get; set; } = "";
    [JsonPropertyName("en")] public string En { get; set; } = "";
    [JsonPropertyName("ja")] public string Ja { get; set; } = "";
    [JsonPropertyName("es")] public string Es { get; set; } = "";

    public string Get(string lang) => lang switch
    {
        "zh" when !string.IsNullOrEmpty(Zh) => Zh,
        "ja" when !string.IsNullOrEmpty(Ja) => Ja,
        "es" when !string.IsNullOrEmpty(Es) => Es,
        _ when !string.IsNullOrEmpty(En) => En,
        _ => Zh,
    };
}

public sealed class StringDef
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("label")] public string Label { get; set; } = "";
    [JsonPropertyName("octave")] public int Octave { get; set; }
    [JsonPropertyName("midi")] public int Midi { get; set; }
    [JsonPropertyName("side")] public string Side { get; set; } = "left";
    [JsonPropertyName("position")] public int Position { get; set; }
    [JsonPropertyName("gauge")] public int Gauge { get; set; } = 3;
    [JsonPropertyName("string_number")] public int StringNumber { get; set; }
}

public sealed class TuningPreset
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("instrument")] public string Instrument { get; set; } = "guitar";
    [JsonPropertyName("accidental_context")] public string AccidentalContext { get; set; } = "sharps";
    [JsonPropertyName("headstock_type")] public string HeadstockType { get; set; } = "3x3";
    [JsonPropertyName("name")] public LocalizedText Name { get; set; } = new();
    [JsonPropertyName("short_name")] public string ShortName { get; set; } = "";
    [JsonPropertyName("strings")] public List<StringDef> Strings { get; set; } = [];
}

public sealed class TuningsDoc
{
    [JsonPropertyName("presets")] public List<TuningPreset> Presets { get; set; } = [];
}

public sealed class ChordBarre
{
    [JsonPropertyName("fret")] public int Fret { get; set; }
    [JsonPropertyName("from_string")] public int FromString { get; set; }
    [JsonPropertyName("to_string")] public int ToStringIndex { get; set; }
}

public sealed class ChordDef
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("name")] public string Name { get; set; } = "";
    [JsonPropertyName("category")] public string Category { get; set; } = "major";
    [JsonPropertyName("frets")] public List<int> Frets { get; set; } = [];
    [JsonPropertyName("base_fret")] public int BaseFret { get; set; } = 1;
    [JsonPropertyName("barre")] public ChordBarre? Barre { get; set; }
    [JsonPropertyName("tip")] public LocalizedText Tip { get; set; } = new();
}

public sealed class ChordsDoc
{
    [JsonPropertyName("chords")] public List<ChordDef> Chords { get; set; } = [];
}

public sealed class RhythmStep
{
    [JsonPropertyName("label")] public string Label { get; set; } = "";
    [JsonPropertyName("type")] public string Type { get; set; } = "";
    [JsonPropertyName("accent")] public bool Accent { get; set; }
}

public sealed class RhythmPattern
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("category")] public string Category { get; set; } = "strum";
    [JsonPropertyName("name")] public LocalizedText Name { get; set; } = new();
    [JsonPropertyName("subtitle")] public LocalizedText Subtitle { get; set; } = new();
    [JsonPropertyName("time_sig_num")] public int TimeSigNum { get; set; } = 4;
    [JsonPropertyName("time_sig_den")] public int TimeSigDen { get; set; } = 4;
    [JsonPropertyName("bpm")] public double Bpm { get; set; } = 100;
    [JsonPropertyName("steps")] public List<RhythmStep> Steps { get; set; } = [];
}

public sealed class RhythmsDoc
{
    [JsonPropertyName("patterns")] public List<RhythmPattern> Patterns { get; set; } = [];
}

public sealed class TonusAppState
{
    public static readonly (string Code, string NativeName)[] SupportedLangs =
    [
        ("en", "English"),
        ("zh", "简体中文"),
        ("zh-Hant", "繁體中文"),
        ("ja", "日本語"),
        ("ko", "한국어"),
        ("es", "Español"),
        ("fr", "Français"),
        ("de", "Deutsch"),
        ("it", "Italiano"),
        ("pt-BR", "Português (Brasil)"),
        ("ru", "Русский"),
        ("uk", "Українська"),
        ("pl", "Polski"),
        ("nl", "Nederlands"),
        ("sv", "Svenska"),
        ("tr", "Türkçe"),
        ("ar", "العربية"),
        ("he", "עברית"),
        ("hi", "हिन्दी"),
        ("id", "Bahasa Indonesia"),
        ("th", "ไทย"),
        ("vi", "Tiếng Việt"),
    ];

    public static bool IsRtlLang(string lang) => lang is "ar" or "he";

    public static string NormalizeLang(string? raw)
    {
        if (string.IsNullOrWhiteSpace(raw)) return "en";
        var lower = raw.Trim().Replace('_', '-').ToLowerInvariant();
        switch (lower)
        {
            case "zh-hans" or "zh-cn" or "zh-sg" or "zh-hans-cn" or "zh-hans-sg": return "zh";
            case "zh-hant" or "zh-tw" or "zh-hk" or "zh-mo" or "zh-hant-tw" or "zh-hant-hk" or "zh-hant-mo": return "zh-Hant";
            case "pt" or "pt-br": return "pt-BR";
            case "iw": return "he";
            case "in": return "id";
        }
        foreach (var (code, _) in SupportedLangs)
        {
            if (string.Equals(code, lower, StringComparison.OrdinalIgnoreCase))
                return code;
        }
        return "en";
    }

    public string Tab { get; set; } = "tuner";
    public string Lang { get; set; } = SpinaDefaults.Language;
    public string Theme { get; set; } = SpinaDefaults.Theme;
    public string Headstock { get; set; } = SpinaDefaults.HeadstockStyle;
    public bool LeftHanded { get; set; } = SpinaDefaults.LeftHanded;
    public string PresetId { get; set; } = SpinaDefaults.PresetId;
    public bool AutoMode { get; set; } = SpinaDefaults.TunerAutoMode;
    public HashSet<string> TunedStrings { get; } = [];
    public int A4Hz { get; set; } = (int)SpinaDefaults.TunerA4Hz;
    public double ToleranceCents { get; set; } = SpinaDefaults.TunerToleranceCents;
    public string Temperament { get; set; } = SpinaDefaults.TunerTemperament;
    public bool SoundEnabled { get; set; } = SpinaDefaults.TunerSoundEnabled;
    public bool HapticsEnabled { get; set; } = SpinaDefaults.TunerHapticsEnabled;
    public int SignalState { get; set; }
    public int Direction { get; set; }
    public double FrequencyHz { get; set; }
    public double Cents { get; set; }
    public int DetectedMidi { get; set; }
    public int MatchedIndex { get; set; } = -1;
    public List<double> Trail { get; set; } = [];
    public int Bpm { get; set; } = (int)SpinaDefaults.MetronomeBpm;
    public int SigNum { get; set; } = 4;
    public int SigDen { get; set; } = 4;
    public bool Compound68 { get; set; }
    public int SwingBps { get; set; } = 5000;
    public string MetroVoice { get; set; } = "wood";
    public double MetroVolume { get; set; } = 0.65;
    public List<long> TapTimestamps { get; set; } = [];
    public bool TrainerEnabled { get; set; }
    public int TrainerTargetBpm { get; set; } = 140;
    public bool MetroRunning { get; set; }
    public int MetroBeat { get; set; }
    public int MetroBar { get; set; } = 1;
    public bool MicActive { get; set; }
    public int CapoFret { get; set; } = (int)SpinaDefaults.TunerCapoFret;
    public int WinWidth { get; set; } = 1120;
    public int WinHeight { get; set; } = 740;
    public string SelectedChordId { get; set; } = "C";
    public string SelectedRhythmId { get; set; } = "folk-island";
    public bool RhythmPlaying { get; set; }
    public int RhythmActiveStep { get; set; } = -1;

    public List<TuningPreset> Presets { get; set; } = [];
    public List<ChordDef> Chords { get; set; } = [];
    public List<RhythmPattern> Rhythms { get; set; } = [];
    public Dictionary<string, JsonElement> I18n { get; set; } = [];

    public string T(string section, string key, string fallback)
    {
        if (!I18n.TryGetValue(Lang, out var root) && !I18n.TryGetValue("en", out root))
            return fallback;
        if (root.TryGetProperty(section, out var sec)
            && sec.TryGetProperty(key, out var val)
            && val.ValueKind == JsonValueKind.String)
            return val.GetString() ?? fallback;
        return fallback;
    }

    public TuningPreset? CurrentPreset => Presets.FirstOrDefault(p => p.Id == PresetId) ?? Presets.FirstOrDefault();

    public static TonusAppState LoadFromDisk(string[] args)
    {
        var st = new TonusAppState();
        var baseDir = AppContext.BaseDirectory;
        var root = Directory.Exists(Path.Combine(baseDir, "contracts"))
            ? Path.Combine(baseDir, "contracts")
            : Path.Combine(Directory.GetCurrentDirectory(), "contracts");

        if (File.Exists(Path.Combine(root, "tunings_seed.json")))
            st.Presets = JsonSerializer.Deserialize<TuningsDoc>(File.ReadAllText(Path.Combine(root, "tunings_seed.json")))?.Presets ?? [];
        if (File.Exists(Path.Combine(root, "chords_seed.json")))
            st.Chords = JsonSerializer.Deserialize<ChordsDoc>(File.ReadAllText(Path.Combine(root, "chords_seed.json")))?.Chords ?? [];
        if (File.Exists(Path.Combine(root, "rhythms_seed.json")))
            st.Rhythms = JsonSerializer.Deserialize<RhythmsDoc>(File.ReadAllText(Path.Combine(root, "rhythms_seed.json")))?.Patterns ?? [];

        foreach (var (lg, _) in SupportedLangs)
        {
            var p = Path.Combine(root, "i18n", $"{lg}.json");
            if (File.Exists(p))
            {
                using var doc = JsonDocument.Parse(File.ReadAllText(p));
                st.I18n[lg] = doc.RootElement.Clone();
            }
        }

        string? presetOverride = null;
        string? fixtureName = null;
        for (int i = 1; i < args.Length; i++)
        {
            var k = args[i];
            var v = i + 1 < args.Length ? args[i + 1] : "";
            switch (k)
            {
                case "--tab": st.Tab = v; i++; break;
                case "--theme": st.Theme = v; i++; break;
                case "--lang": st.Lang = NormalizeLang(v); i++; break;
                case "--headstock": st.Headstock = v; i++; break;
                case "--preset":
                    if (i + 1 >= args.Length || string.IsNullOrWhiteSpace(v))
                        throw new ArgumentException("Missing value for --preset");
                    presetOverride = v;
                    i++;
                    break;
                case "--left-handed": st.LeftHanded = true; break;
                case "--win-size":
                    if (i + 1 < args.Length)
                    {
                        var parts = v.Split('x', 'X');
                        if (parts.Length == 2
                            && int.TryParse(parts[0], out int ww) && ww >= 320
                            && int.TryParse(parts[1], out int hh) && hh >= 240)
                        {
                            st.WinWidth = ww;
                            st.WinHeight = hh;
                            i++;
                        }
                    }
                    break;
                case "--fixture":
                    if (i + 1 >= args.Length || string.IsNullOrWhiteSpace(v))
                        throw new ArgumentException("Missing value for --fixture");
                    fixtureName = v;
                    i++;
                    break;
            }
        }
        if (presetOverride != null)
        {
            if (st.Presets.All(p => p.Id != presetOverride))
                throw new ArgumentException($"Unknown --preset '{presetOverride}'");
            st.PresetId = presetOverride;
        }
        if (fixtureName != null)
            st.ApplyFixture(fixtureName);
        return st;
    }

    public void ApplyFixture(string name)
    {
        switch (name)
        {
            case "active_pitch_lock":
                Tab = "tuner";
                MicActive = true;
                TunedStrings.Clear();
                var activePreset = CurrentPreset;
                if (activePreset != null && activePreset.Strings.Count > 0)
                {
                    int targetIdx = Math.Min(2, activePreset.Strings.Count - 1);
                    for (int sIdx = 0; sIdx < targetIdx; sIdx++)
                        TunedStrings.Add(activePreset.Strings[sIdx].Id);
                    var target = activePreset.Strings[targetIdx];
                    MatchedIndex = targetIdx;
                    DetectedMidi = target.Midi;
                    FrequencyHz = 440.0 * Math.Pow(2.0, (target.Midi - 69) / 12.0);
                }
                else
                {
                    MatchedIndex = 0;
                    DetectedMidi = 50;
                    FrequencyHz = 146.832;
                }
                SignalState = 5;
                Direction = 3;
                Cents = 0.4;
                Trail = Enumerable.Range(0, 28).Select(i => i > 19 ? 0.3 : (28 - i) * 0.55 * Math.Sin(i * 0.45)).ToList();
                break;
            case "bass_b0_lock":
                Tab = "tuner";
                MicActive = true;
                PresetId = "bass-5-standard";
                Headstock = "electric";
                SignalState = 5;
                Direction = 3;
                FrequencyHz = 30.868;
                Cents = -0.3;
                DetectedMidi = 23;
                MatchedIndex = 0;
                Trail = Enumerable.Range(0, 24).Select(i => i > 17 ? -0.3 : (i - 24) * 0.35).ToList();
                break;
            case "metronome_mid_beat_trainer_on":
                Tab = "metronome";
                SigNum = 6;
                SigDen = 8;
                Compound68 = true;
                Bpm = 72;
                SwingBps = 5800;
                TrainerEnabled = true;
                TrainerTargetBpm = 112;
                MetroRunning = true;
                MetroBeat = 1;
                MetroBar = 7;
                break;
            case "chord_capo_base_fret":
                Tab = "chords";
                CapoFret = 2;
                SelectedChordId = "Bm";
                break;
            case "rhythm_playback":
                Tab = "rhythms";
                SelectedRhythmId = "folk-island";
                RhythmPlaying = true;
                RhythmActiveStep = 3;
                break;
            case "settings_toggles_on":
                Tab = "settings";
                Theme = "amber";
                Headstock = "classical";
                Temperament = "sweetened";
                LeftHanded = true;
                SoundEnabled = true;
                HapticsEnabled = true;
                TrainerEnabled = true;
                break;
        }
    }
}
