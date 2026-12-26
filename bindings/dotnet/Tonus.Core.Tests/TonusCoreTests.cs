using System.Runtime.InteropServices;
using Tonus.Core;
using Xunit;

namespace Tonus.Core.Tests;

public class TonusCoreTests
{
    [Fact]
    public void StructLayoutsMatchAbiHeader()
    {
        unsafe
        {
            Assert.Equal(16, sizeof(TonusEngineConfig));
            Assert.Equal(12, TonusNative.MaxStrings);
            Assert.Equal(8, TonusNative.MaxChordStrings);
            Assert.Equal(8, sizeof(TonusSpellContext));
            Assert.Equal(40, sizeof(TonusChordQuery));
            Assert.Equal(28, sizeof(TonusChordVoicing));
            Assert.Equal(40, sizeof(TonusMetroConfig));
            Assert.Equal(76, sizeof(TonusRuntimeConfig));
            Assert.Equal(64, sizeof(TonusTunerFrame));
        }
        Assert.Equal(1u, TonusNative.ExpectedAbiVersion);
    }

    [Fact]
    public void SpellNoteHonorsContext()
    {
        Assert.Equal("E", TonusTheoryHelper.SpellNote(64, TonusAccidentalPref.Auto, 0, false));
        Assert.Equal("C#", TonusTheoryHelper.SpellNote(61, TonusAccidentalPref.Sharps, 0, false));
        Assert.Equal("Db", TonusTheoryHelper.SpellNote(61, TonusAccidentalPref.Flats, 0, false));
        Assert.Equal("Eb", TonusTheoryHelper.SpellNote(63, TonusAccidentalPref.Auto, -3, true));
    }

    [Fact]
    public void TransposeChordHandlesCapo()
    {
        Assert.Equal("D", TonusTheoryHelper.TransposeChordName("C", 2));
        Assert.Equal("C#m", TonusTheoryHelper.TransposeChordName("Bm", 2));
        Assert.Equal("G", TonusTheoryHelper.TransposeChordName("F", 2));
        Assert.Equal("E/G#", TonusTheoryHelper.TransposeChordName("D/F#", 2));
        Assert.Equal("Eb", TonusTheoryHelper.TransposeChordName("C", 3, preferFlats: true));
    }

    [Fact]
    public void MidiToHzMatchesA440AndBassB0()
    {
        Assert.Equal(440.0, TonusTheoryHelper.MidiToHz(69, 440.0), precision: 4);
        Assert.Equal(30.8677, TonusTheoryHelper.MidiToHz(23, 440.0), precision: 3);
        Assert.Equal(442.0, TonusTheoryHelper.MidiToHz(69, 442.0), precision: 4);
    }
}
