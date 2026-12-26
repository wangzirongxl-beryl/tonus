namespace Tonus.App;

/// Canonical headstock studio photographs and peg coordinates ported verbatim from
/// <c>apple/Shared/Components/HeadstockView.swift</c> (896x1200 studio bare-wood artwork).
public static class HeadstockArtwork
{
    public const double PhotoWidth = 896.0;
    public const double PhotoHeight = 1200.0;

    public readonly record struct PegPoint(double PostX, double PostY, double KnobX, double KnobY);
    public readonly record struct MappedPeg(int Index, StringDef Def, PegPoint Point);

    public static string? ResolvePhotoKind(TuningPreset? preset, string style)
    {
        if (preset == null || preset.HeadstockType == "none" || preset.Strings.Count == 0)
            return null;
        if (preset.Instrument == "bass" && preset.HeadstockType == "4inline" && preset.Strings.Count == 4)
            return "bass";
        if (preset.Instrument == "ukulele" && preset.HeadstockType == "2x2" && preset.Strings.Count == 4)
            return "ukulele";
        bool is6StringGuitar = preset.Instrument == "guitar"
            && !preset.PairedCourses
            && preset.Strings.Count == 6
            && (preset.HeadstockType == "3x3" || preset.HeadstockType == "6inline");
        if (!is6StringGuitar)
            return null;
        return style switch
        {
            "electric" => "electric",
            "classical" => "classical",
            "minimal" => "minimal",
            _ => "acoustic",
        };
    }

    public static string StudioBgResourceKey(string kind) => kind switch
    {
        "acoustic" => "TonusStudioAcousticBrush",
        "classical" => "TonusStudioClassicalBrush",
        "minimal" => "TonusStudioMinimalBrush",
        "electric" => "TonusStudioElectricBrush",
        "bass" => "TonusStudioBassBrush",
        "ukulele" => "TonusStudioUkuleleBrush",
        _ => "TonusStudioMinimalBrush",
    };

    public static double DialDiameter(string kind) => kind switch
    {
        "electric" => 34,
        "bass" => 42,
        _ => 40,
    };

    public static PegPoint[] LeftPoints(string kind) => kind switch
    {
        "acoustic" => [new(37.8, 25.0, 20.5, 25.0), new(39.0, 43.3, 21.5, 43.3), new(39.2, 61.5, 22.5, 61.5)],
        "classical" => [new(40.5, 33.8, 19.5, 33.8), new(40.5, 48.2, 19.9, 48.2), new(41.2, 62.8, 20.5, 62.8)],
        "minimal" => [new(38.0, 27.0, 20.0, 27.0), new(38.4, 43.6, 20.6, 43.6), new(38.0, 60.3, 20.0, 60.3)],
        "electric" => [
            new(56.5, 15.2, 40.0, 15.2), new(53.0, 25.0, 35.6, 25.0), new(49.2, 35.2, 32.0, 35.2),
            new(45.2, 45.4, 28.5, 45.4), new(41.2, 55.5, 25.0, 55.5), new(37.2, 65.5, 21.4, 65.5),
        ],
        "bass" => [
            new(54.4, 20.6, 31.9, 20.6), new(49.4, 36.2, 27.2, 36.2),
            new(44.5, 51.8, 22.6, 51.8), new(39.5, 67.5, 17.4, 67.5),
        ],
        "ukulele" => [new(37.2, 28.5, 17.8, 28.5), new(38.2, 57.0, 18.8, 57.0)],
        _ => [],
    };

    public static PegPoint[] RightPoints(string kind) => kind switch
    {
        "acoustic" => [new(63.5, 25.0, 81.5, 25.0), new(62.4, 43.3, 80.5, 43.3), new(62.2, 61.5, 79.5, 61.5)],
        "classical" => [new(60.5, 33.8, 82.6, 33.8), new(60.5, 48.2, 81.9, 48.2), new(60.2, 62.8, 81.2, 62.8)],
        "minimal" => [new(63.0, 27.0, 80.9, 27.0), new(62.4, 43.6, 80.4, 43.6), new(62.8, 60.3, 80.6, 60.3)],
        "ukulele" => [new(63.0, 28.5, 82.2, 28.5), new(62.0, 57.0, 81.2, 57.0)],
        _ => [],
    };

    public static List<MappedPeg> MapPhotoPegs(TuningPreset preset, string kind, bool leftHanded)
    {
        PegPoint Mirror(PegPoint p) => leftHanded ? new(100 - p.PostX, p.PostY, 100 - p.KnobX, p.KnobY) : p;
        var indexed = preset.Strings.Select((s, i) => (Index: i, Def: s)).ToList();
        var leftPts = LeftPoints(kind);
        var rightPts = RightPoints(kind);
        List<(int Index, StringDef Def)> leftStrs;
        List<(int Index, StringDef Def)> rightStrs;

        if (kind is "electric" or "bass")
        {
            leftStrs = indexed.OrderBy(x => x.Def.StringNumber > 0 ? x.Def.StringNumber : preset.Strings.Count - x.Index).ToList();
            rightStrs = [];
        }
        else
        {
            var byLeft = indexed.Where(x => x.Def.Side == "left").OrderByDescending(x => x.Def.Position).ToList();
            var byRight = indexed.Where(x => x.Def.Side != "left").OrderByDescending(x => x.Def.Position).ToList();
            if (byLeft.Count == leftPts.Length && byRight.Count == rightPts.Length)
            {
                leftStrs = byLeft;
                rightStrs = byRight;
            }
            else
            {
                var desc = indexed.OrderByDescending(x => x.Def.StringNumber > 0 ? x.Def.StringNumber : preset.Strings.Count - x.Index).ToList();
                int split = Math.Min(leftPts.Length, desc.Count);
                leftStrs = desc.Take(split).Reverse().ToList();
                rightStrs = desc.Skip(split).ToList();
            }
        }

        var result = new List<MappedPeg>();
        for (int i = 0; i < leftStrs.Count && i < leftPts.Length; i++)
            result.Add(new(leftStrs[i].Index, leftStrs[i].Def, Mirror(leftPts[i])));
        for (int i = 0; i < rightStrs.Count && i < rightPts.Length; i++)
            result.Add(new(rightStrs[i].Index, rightStrs[i].Def, Mirror(rightPts[i])));
        return result;
    }
}
