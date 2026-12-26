using System.Text;

namespace Tonus.Core;

/// <summary>
/// Safe managed helpers wrapping <see cref="TonusNative"/> with deterministic fallback
/// when <c>tonus_ffi.dll</c> has not yet been staged (e.g., on .NET-only developer hosts).
/// </summary>
public static class TonusTheoryHelper
{
    private static readonly string[] Sharps = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    private static readonly string[] Flats = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];

    public static string SpellNote(
        int midi,
        TonusAccidentalPref pref = TonusAccidentalPref.Auto,
        int keySignatureFifths = 0,
        bool tuningIsFlat = false)
    {
        if (TonusNative.IsNativeAvailable)
        {
            unsafe
            {
                var ctx = new TonusSpellContext
                {
                    KeySignatureFifths = keySignatureFifths,
                    AccidentalPref = (byte)pref,
                    TuningIsFlat = (byte)(tuningIsFlat ? 1 : 0),
                };
                byte* buf = stackalloc byte[16];
                if (TonusNative.TheorySpellNote(midi, &ctx, buf, 16) == TonusStatus.Ok)
                {
                    int len = 0;
                    while (len < 16 && buf[len] != 0) len++;
                    return Encoding.UTF8.GetString(buf, len);
                }
            }
        }

        int pc = ((midi % 12) + 12) % 12;
        bool useFlats = pref == TonusAccidentalPref.Flats
            || (pref == TonusAccidentalPref.Auto && (tuningIsFlat || keySignatureFifths < 0));
        return useFlats ? Flats[pc] : Sharps[pc];
    }

    public static string TransposeChordName(string chordName, int semitones, bool preferFlats = false)
    {
        if (semitones == 0 || string.IsNullOrEmpty(chordName)) return chordName;
        int slashIdx = chordName.IndexOf('/');
        if (slashIdx > 0 && slashIdx < chordName.Length - 1)
        {
            string main = TransposeSingleSymbol(chordName[..slashIdx], semitones, preferFlats);
            string bass = TransposeSingleSymbol(chordName[(slashIdx + 1)..], semitones, preferFlats);
            return $"{main}/{bass}";
        }
        return TransposeSingleSymbol(chordName, semitones, preferFlats);
    }

    private static string TransposeSingleSymbol(string symbol, int semitones, bool preferFlats)
    {
        if (string.IsNullOrEmpty(symbol)) return symbol;
        int rootLen = symbol.Length >= 2 && (symbol[1] == '#' || symbol[1] == 'b') ? 2 : 1;
        string root = symbol[..rootLen];
        string suffix = symbol[rootLen..];
        int pc = Array.IndexOf(Sharps, root);
        if (pc < 0) pc = Array.IndexOf(Flats, root);
        if (pc < 0) return symbol;
        int next = ((pc + semitones) % 12 + 12) % 12;
        bool useFlats = preferFlats || root.EndsWith('b');
        return $"{(useFlats ? Flats[next] : Sharps[next])}{suffix}";
    }

    public static double MidiToHz(int midi, double a4Hz = 440.0)
        => a4Hz * Math.Pow(2.0, (midi - 69) / 12.0);
}
