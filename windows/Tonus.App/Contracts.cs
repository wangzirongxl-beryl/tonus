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

public sealed class TuningFamilyDef
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("name_key")] public string NameKey { get; set; } = "";
    [JsonPropertyName("icon")] public string Icon { get; set; } = "guitar";
    [JsonPropertyName("sort_order")] public int SortOrder { get; set; }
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
    [JsonPropertyName("course_id")] public int? CourseId { get; set; }
    [JsonPropertyName("course_role")] public string? CourseRole { get; set; }
}

public sealed class TuningPreset
{
    [JsonPropertyName("id")] public string Id { get; set; } = "";
    [JsonPropertyName("instrument")] public string Instrument { get; set; } = "guitar";
    [JsonPropertyName("family")] public string Family { get; set; } = "";
    [JsonPropertyName("variant")] public string Variant { get; set; } = "";
    [JsonPropertyName("category")] public string Category { get; set; } = "";
    [JsonPropertyName("dsp_profile")] public string DspProfile { get; set; } = "";
    [JsonPropertyName("string_count")] public int StringCount { get; set; }
    [JsonPropertyName("paired_courses")] public bool PairedCourses { get; set; }
    [JsonPropertyName("accidental_context")] public string AccidentalContext { get; set; } = "sharps";
    [JsonPropertyName("headstock_type")] public string HeadstockType { get; set; } = "3x3";
    [JsonPropertyName("name_key")] public string? NameKey { get; set; }
    [JsonPropertyName("name")] public LocalizedText Name { get; set; } = new();
    [JsonPropertyName("short_name")] public string ShortName { get; set; } = "";
    [JsonPropertyName("strings")] public List<StringDef> Strings { get; set; } = [];
    [JsonPropertyName("is_custom")] public bool? IsCustom { get; set; }
    [JsonPropertyName("created_at_unix_s")] public long? CreatedAtUnixS { get; set; }
    [JsonPropertyName("updated_at_unix_s")] public long? UpdatedAtUnixS { get; set; }
}

public sealed class TuningsDoc
{
    [JsonPropertyName("families")] public List<TuningFamilyDef> Families { get; set; } = [];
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

    public List<TuningFamilyDef> Families { get; set; } = [];
    public List<TuningPreset> Presets { get; set; } = [];
    public List<TuningPreset> CustomTunings { get; set; } = [];
    public List<ChordDef> Chords { get; set; } = [];
    public List<RhythmPattern> Rhythms { get; set; } = [];
    public Dictionary<string, JsonElement> I18n { get; set; } = [];

    public IEnumerable<TuningPreset> AllPresets => Presets.Concat(CustomTunings);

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

    public TuningPreset? CurrentPreset => AllPresets.FirstOrDefault(p => p.Id == PresetId) ?? Presets.FirstOrDefault();

    public static TonusAppState LoadFromDisk(string[] args)
    {
        var st = new TonusAppState();
        var baseDir = AppContext.BaseDirectory;
        var root = Directory.Exists(Path.Combine(baseDir, "contracts"))
            ? Path.Combine(baseDir, "contracts")
            : Path.Combine(Directory.GetCurrentDirectory(), "contracts");

        if (File.Exists(Path.Combine(root, "tunings_seed.json")))
        {
            var tDoc = JsonSerializer.Deserialize<TuningsDoc>(File.ReadAllText(Path.Combine(root, "tunings_seed.json")));
            st.Families = tDoc?.Families ?? [];
            st.Presets = tDoc?.Presets ?? [];
        }
        st.LoadCustomTuningsFromDisk();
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
            if (st.AllPresets.All(p => p.Id != presetOverride))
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

    public static readonly string[] CustomInstrumentIds =
    [
        "guitar", "bass", "ukulele", "violin", "viola", "cello",
        "double_bass", "banjo", "mandolin", "cavaquinho", "balalaika",
    ];

    public static readonly string[] CategoryOrder = ["standard", "power", "open", "extras", "custom"];

    public static string PresetFamilyOf(TuningPreset p) => p.IsCustom == true
        ? "custom"
        : !string.IsNullOrEmpty(p.Family)
            ? p.Family
            : p.Instrument switch
            {
                "violin" or "viola" or "cello" or "double_bass" => "violin-family",
                _ => string.IsNullOrEmpty(p.Instrument) ? "guitar" : p.Instrument,
            };

    public static string PresetVariantOf(TuningPreset p) => !string.IsNullOrEmpty(p.Variant)
        ? p.Variant
        : p.Instrument == "chromatic"
            ? "chromatic"
            : $"{(p.Strings.Count > 0 ? p.Strings.Count : 6)}-string";

    public static string PresetCategoryOf(TuningPreset p) => p.IsCustom == true
        ? "custom"
        : string.IsNullOrEmpty(p.Category) ? "standard" : p.Category;

    public static byte ResolveDspProfileByte(TuningPreset? p)
    {
        var key = !string.IsNullOrEmpty(p?.DspProfile) ? p!.DspProfile : p?.Instrument ?? "guitar";
        return key switch
        {
            "bass" or "double_bass" => 1,
            "ukulele" or "violin" or "banjo" or "mandolin" or "cavaquinho" or "balalaika" => 2,
            "chromatic" => 3,
            _ => 0,
        };
    }

    public string ResolveNameKey(string? nameKey, string fallback)
    {
        if (string.IsNullOrEmpty(nameKey)) return fallback;
        int dot = nameKey.IndexOf('.');
        if (dot > 0 && dot < nameKey.Length - 1)
            return T(nameKey[..dot], nameKey[(dot + 1)..], fallback);
        return fallback;
    }

    public string LocalizedPresetName(TuningPreset p)
    {
        var fb = p.Name.Get(Lang);
        if (string.IsNullOrEmpty(fb)) fb = string.IsNullOrEmpty(p.ShortName) ? p.Id : p.ShortName;
        if (p.IsCustom == true) return !string.IsNullOrEmpty(p.Name.En) ? p.Name.En : fb;
        return ResolveNameKey(p.NameKey ?? $"tuningPresets.{p.Id}", fb);
    }

    public string LocalizedFamilyName(TuningFamilyDef fam) => ResolveNameKey(fam.NameKey, fam.Id);

    public string LocalizedInstrumentName(string instId) =>
        T("instruments", instId == "double_bass" ? "doubleBass" : instId, instId);

    public string LocalizedVariantName(string v) => T("tuningVariants", v, v);
    public string LocalizedCategoryName(string c) => T("tuningCategories", c, c);

    public string CompactPresetBadge(TuningPreset p)
    {
        if (p.IsCustom == true) return T("tuningCategories", "custom", "Custom");
        if (p.Instrument == "chromatic") return T("instruments", "chromatic", "Chromatic");
        if (p.PairedCourses && p.Strings.Count == 12) return T("tuningVariants", "12-string", "12-String");
        if (p.PairedCourses && p.Strings.Count == 8) return T("tuningPicker", "pairedBadge", "Paired");
        if (p.Id == "ukulele-low-g") return T("instruments", "ukeLowG", "Low G");
        if (p.Id == "ukulele-standard") return T("instruments", "ukeHighG", "High G");
        return LocalizedVariantName(PresetVariantOf(p));
    }

    public List<string> VariantsForFamily(string familyId) =>
        Presets.Where(p => PresetFamilyOf(p) == familyId).Select(PresetVariantOf).Distinct().ToList();

    public List<TuningPreset> SearchCatalogPresets(string query)
    {
        var q = query.Trim().ToLowerInvariant();
        if (string.IsNullOrEmpty(q)) return AllPresets.ToList();
        return AllPresets.Where(p =>
            p.Id.Contains(q, StringComparison.OrdinalIgnoreCase)
            || p.ShortName.Contains(q, StringComparison.OrdinalIgnoreCase)
            || LocalizedPresetName(p).Contains(q, StringComparison.OrdinalIgnoreCase)
            || p.Name.En.Contains(q, StringComparison.OrdinalIgnoreCase)
            || p.Name.Zh.Contains(q, StringComparison.OrdinalIgnoreCase)
            || p.Instrument.Contains(q, StringComparison.OrdinalIgnoreCase)
            || PresetFamilyOf(p).Contains(q, StringComparison.OrdinalIgnoreCase)
            || PresetVariantOf(p).Contains(q, StringComparison.OrdinalIgnoreCase)
            || PresetCategoryOf(p).Contains(q, StringComparison.OrdinalIgnoreCase)
            || p.Strings.Any(s => $"{s.Label}{s.Octave}".Contains(q, StringComparison.OrdinalIgnoreCase))
        ).ToList();
    }

    private static string CustomTuningsFilePath()
    {
        var root = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        if (string.IsNullOrEmpty(root)) root = AppContext.BaseDirectory;
        return Path.Combine(root, "Tonus", "custom_tunings_v1.json");
    }

    public void LoadCustomTuningsFromDisk()
    {
        try
        {
            var path = CustomTuningsFilePath();
            if (!File.Exists(path)) return;
            using var doc = JsonDocument.Parse(File.ReadAllText(path));
            if (doc.RootElement.ValueKind != JsonValueKind.Array) return;
            var builtinIds = Presets.Select(p => p.Id).ToHashSet();
            var seen = new HashSet<string>();
            var parsed = new List<TuningPreset>();
            foreach (var elem in doc.RootElement.EnumerateArray())
            {
                if (parsed.Count >= 64) break;
                try
                {
                    var c = elem.Deserialize<TuningPreset>();
                    if (c != null
                        && !string.IsNullOrWhiteSpace(c.Id)
                        && c.Id.Length <= 64
                        && !builtinIds.Contains(c.Id)
                        && !string.IsNullOrWhiteSpace(c.Name?.En)
                        && c.Name.En.Trim().Length <= 80
                        && Array.IndexOf(CustomInstrumentIds, c.Instrument) >= 0
                        && c.Strings != null
                        && c.Strings.Count is >= 1 and <= 12
                        && c.Strings.All(s => s != null && s.Midi is >= 12 and <= 108)
                        && seen.Add(c.Id))
                    {
                        parsed.Add(c);
                    }
                }
                catch { continue; }
            }
            CustomTunings = parsed;
        }
        catch { }
    }

    public bool SaveCustomTuningsToDisk(out string? error)
    {
        string? tmp = null;
        try
        {
            var path = CustomTuningsFilePath();
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            tmp = path + ".tmp";
            File.WriteAllText(tmp, JsonSerializer.Serialize(CustomTunings));
            File.Move(tmp, path, overwrite: true);
            error = null;
            return true;
        }
        catch (Exception ex)
        {
            try { if (tmp != null && File.Exists(tmp)) File.Delete(tmp); } catch { }
            error = ex.Message;
            return false;
        }
    }

    public static string DefaultHeadstockFor(string instrument, int stringCount, bool paired) => (instrument, stringCount, paired) switch
    {
        (_, 12, true) => "6x6",
        (_, 8, true) => "4x4",
        ("guitar", 6, false) => "3x3",
        ("guitar", 7 or 8, false) => "6inline",
        ("bass", 4, false) => "4inline",
        ("bass", 5, false) => "5inline",
        ("bass", 6, false) => "3x3",
        ("double_bass", 5, false) => "3x2",
        ("banjo", 5, false) => "4x1",
        ("balalaika", 3, _) => "2x1",
        ("ukulele" or "violin" or "viola" or "cello" or "double_bass" or "banjo" or "mandolin" or "cavaquinho", 4, false) => "2x2",
        _ => "custom",
    };

    public (TuningPreset? Tuning, string? Error) BuildAndSaveCustomTuning(
        string? existingId, string rawName, string instrument, bool pairedReq, List<int> midis)
    {
        var name = rawName.Trim();
        if (string.IsNullOrEmpty(name) || name.Length > 80)
            return (null, "Name must be 1–80 characters.");
        if (Array.IndexOf(CustomInstrumentIds, instrument) < 0)
            return (null, $"Unsupported instrument '{instrument}'.");
        if (midis.Count is < 1 or > 12)
            return (null, "String count must be 1–12.");
        var prevCopy = CustomTunings.ToList();
        LoadCustomTuningsFromDisk();
        bool isUpdate = existingId != null && CustomTunings.Any(c => c.Id == existingId);
        if (!isUpdate && CustomTunings.Count >= 64)
        {
            CustomTunings = prevCopy;
            return (null, "Maximum of 64 custom tunings reached.");
        }

        string id;
        if (isUpdate)
        {
            id = existingId!;
        }
        else
        {
            var slug = new string(name.ToLowerInvariant().Select(ch => char.IsAsciiLetterOrDigit(ch) ? ch : '-').ToArray()).Trim('-');
            if (string.IsNullOrEmpty(slug)) slug = "tuning";
            if (slug.Length > 36) slug = slug[..36];
            var taken = Presets.Select(p => p.Id).Concat(CustomTunings.Select(c => c.Id)).ToHashSet();
            id = $"custom-{slug}";
            int seq = 2;
            while (taken.Contains(id)) { id = $"custom-{slug}-{seq}"; seq++; }
        }

        bool paired = pairedReq && midis.Count is 6 or 8 or 12;
        string hs = DefaultHeadstockFor(instrument, midis.Count, paired);
        string[] sharps = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
        var strings = new List<StringDef>(midis.Count);
        int leftN = (midis.Count + 1) / 2;
        for (int i = 0; i < midis.Count; i++)
        {
            int midi = midis[i];
            if (midi is < 12 or > 108)
                return (null, $"String {i + 1} MIDI out of 12..108 range.");
            string lbl = sharps[((midi % 12) + 12) % 12];
            int oct = (int)Math.Floor(midi / 12.0) - 1;
            string side;
            int pos;
            if (hs is "4inline" or "5inline") { side = "left"; pos = i; }
            else if (hs == "2x1" && midis.Count == 3) { side = i < 2 ? "left" : "right"; pos = i < 2 ? i : 0; }
            else if (hs == "4x1" && midis.Count == 5) { side = i < 3 ? "left" : "right"; pos = i == 0 ? 2 : i < 3 ? i - 1 : (4 - i); }
            else if (i < leftN) { side = "left"; pos = i; }
            else { side = "right"; pos = Math.Max(0, (midis.Count - leftN) - 1 - (i - leftN)); }

            int? cid = paired ? (midis.Count / 2) - (i / 2) : null;
            string? role = null;
            if (paired)
            {
                int? partner = (i % 2 == 0) ? (i + 1 < midis.Count ? midis[i + 1] : null) : midis[i - 1];
                role = partner == midi ? "unison" : (partner != null && midi - partner == 12) ? "octave" : "primary";
            }

            strings.Add(new StringDef
            {
                Id = $"s{i + 1}-{lbl}{oct}",
                Label = lbl,
                Octave = oct,
                Midi = midi,
                Side = side,
                Position = pos,
                Gauge = Math.Clamp(midis.Count - i, 1, 8),
                StringNumber = midis.Count - i,
                CourseId = cid,
                CourseRole = role,
            });
        }

        long now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var prev = CustomTunings.FirstOrDefault(c => c.Id == id);
        var built = new TuningPreset
        {
            Id = id,
            Instrument = instrument,
            Family = "custom",
            Variant = $"{midis.Count}-string",
            Category = "custom",
            DspProfile = ResolveDspProfileByte(new TuningPreset { Instrument = instrument }) switch { 1 => "bass", 2 => "ukulele", _ => "guitar" },
            StringCount = midis.Count,
            PairedCourses = paired,
            AccidentalContext = "sharps",
            HeadstockType = hs,
            Name = new LocalizedText { En = name, Zh = name, Ja = name, Es = name },
            ShortName = name.Length > 16 ? name[..16] : name,
            Strings = strings,
            IsCustom = true,
            CreatedAtUnixS = prev?.CreatedAtUnixS ?? now,
            UpdatedAtUnixS = now,
        };
        int idx = CustomTunings.FindIndex(c => c.Id == built.Id);
        if (idx >= 0) CustomTunings[idx] = built;
        else CustomTunings.Add(built);
        if (!SaveCustomTuningsToDisk(out var saveErr))
        {
            CustomTunings = prevCopy;
            return (null, saveErr ?? "Failed to save custom tuning.");
        }
        return (built, null);
    }
}
