using System.Runtime.InteropServices;
using Microsoft.UI;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Spina.Generated;
using Tonus.Core;
using Windows.Graphics;
using Windows.UI.ViewManagement;
using WinRT.Interop;

namespace Tonus.App;

public sealed partial class MainWindow : Window
{
    [DllImport("user32.dll")]
    private static extern uint GetDpiForWindow(nint hwnd);

    private readonly TonusAppState _state;
    private readonly TonusKernelClient _kernel = new();
    private readonly AccessibilitySettings _a11y = new();
    private nint _tonusEngine;
    private nint _wasapiHandle;
    private bool _micActive;
    private bool _metroAudioActive;
    private Microsoft.UI.Dispatching.DispatcherQueueTimer? _metroUiTimer;
    private TextBlock? _metroBarText;
    private TextBlock? _metroBpmText;
    private Slider? _metroBpmSlider;
    private readonly List<(Border Dot, TextBlock Label)> _metroBeatNodes = [];
    private string? _audioErrorMessage;
    private string? _metroErrorMessage;
    private bool _suppressNav;
    private SpinaAdaptiveLayout _layout = SpinaAdaptive.Classify(1120, 740);
    private Dictionary<string, Microsoft.UI.Xaml.Media.SolidColorBrush> _palette = [];

    private static partial class WasapiNative
    {
        private const string DllName = "tonus_audio_wasapi";

        [LibraryImport(DllName, EntryPoint = "tonus_wasapi_default_capture_rate")]
        internal static partial uint DefaultCaptureRate();

        [LibraryImport(DllName, EntryPoint = "tonus_wasapi_default_render_rate")]
        internal static partial uint DefaultRenderRate();

        [LibraryImport(DllName, EntryPoint = "tonus_wasapi_set_capture_enabled")]
        internal static partial void SetCaptureEnabled(nint handle, int enabled);

        [LibraryImport(DllName, EntryPoint = "tonus_wasapi_get_capture_status")]
        internal static partial int GetCaptureStatus(nint handle);

        [LibraryImport(DllName, EntryPoint = "tonus_wasapi_get_metro_snapshot")]
        internal static unsafe partial void GetMetroSnapshot(nint handle, ulong* outBar, byte* outBeat, uint* outBpmMilli);

        [LibraryImport(DllName, EntryPoint = "tonus_wasapi_set_expected_rate")]
        internal static partial void SetExpectedRate(nint handle, uint expectedRateHz);

        [LibraryImport(DllName, EntryPoint = "tonus_wasapi_create")]
        internal static partial nint Create(nint engine);

        [LibraryImport(DllName, EntryPoint = "tonus_wasapi_start")]
        internal static partial int Start(nint handle);

        [LibraryImport(DllName, EntryPoint = "tonus_wasapi_stop")]
        internal static partial void Stop(nint handle);

        [LibraryImport(DllName, EntryPoint = "tonus_wasapi_destroy")]
        internal static partial void Destroy(nint handle);
    }

    public MainWindow(string[] cliArgs)
    {
        InitializeComponent();
        _state = TonusAppState.LoadFromDisk(cliArgs);
        _micActive = _state.MicActive;
        _ = _kernel.Open("{}");
        Closed += (_, _) =>
        {
            StopMetroTransportAndTimer();
            StopAndReleaseWasapi();
            _kernel.Dispose();
        };

        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);

        NavView.CompactModeThresholdWidth = SpinaAdaptive.TierSpecFor(SpinaSizeClass.MediumFold).MinWidthDip;
        NavView.ExpandedModeThresholdWidth = SpinaAdaptive.TierSpecFor(SpinaSizeClass.Expanded).MinWidthDip;

        var (actualLogicalW, actualLogicalH) = ResizeAndFitWorkArea(_state.WinWidth, _state.WinHeight);
        _layout = SpinaAdaptive.Classify(actualLogicalW, actualLogicalH);
        RootGrid.SizeChanged += RootGrid_SizeChanged;
        RootGrid.Loaded += (_, _) =>
        {
            if (RootGrid.XamlRoot != null)
            {
                _lastRasterizationScale = RootGrid.XamlRoot.RasterizationScale;
                RootGrid.XamlRoot.Changed += XamlRoot_Changed;
            }
        };
        WireAccessibilityEvents();

        ApplyAdaptiveChrome(_layout);
        ApplyTheme();
        SyncNavSelection();
        RenderActiveTab();
        // Re-apply caption button colors after WinUI TitleBar finishes loading / window activates.
        AppTitleBar.Loaded += (_, _) => ApplyTitleBarCaptionColors();
        Activated += (_, _) => ApplyTitleBarCaptionColors();
    }

    private bool _applyingTheme;
    private double _lastRasterizationScale = 1.0;

    private void XamlRoot_Changed(XamlRoot sender, XamlRootChangedEventArgs args)
    {
        if (Math.Abs(sender.RasterizationScale - _lastRasterizationScale) < 0.01) return;
        _lastRasterizationScale = sender.RasterizationScale;
        var next = SpinaAdaptive.Classify(RootGrid.ActualWidth, RootGrid.ActualHeight);
        if (next == _layout) return;
        _layout = next;
        ApplyAdaptiveChrome(next);
        RenderActiveTab();
    }

    private void WireAccessibilityEvents()
    {
        try
        {
            _a11y.HighContrastChanged += OnHighContrastChanged;
            Closed += (_, _) =>
            {
                try { _a11y.HighContrastChanged -= OnHighContrastChanged; }
                catch (COMException) { }
            };
        }
        catch (COMException)
        {
            // Unpackaged WinUI 3 apps (WindowsPackageType=None) lack a CoreWindow;
            // fall back cleanly to RootGrid.ActualThemeChanged below.
        }
        RootGrid.ActualThemeChanged += (_, _) =>
        {
            if (_applyingTheme) return;
            ApplyTheme();
            RenderActiveTab();
        };
    }

    private void OnHighContrastChanged(AccessibilitySettings sender, object args)
    {
        DispatcherQueue.TryEnqueue(() =>
        {
            if (_applyingTheme) return;
            ApplyTheme();
            RenderActiveTab();
        });
    }

    private void RootGrid_SizeChanged(object sender, SizeChangedEventArgs e)
    {
        var next = SpinaAdaptive.Classify(e.NewSize.Width, e.NewSize.Height);
        bool changed = next.SizeClass != _layout.SizeClass
            || next.EffectivePaneCount != _layout.EffectivePaneCount
            || next.IsCompactHeight != _layout.IsCompactHeight;
        _layout = next;
        ApplyAdaptiveChrome(next);
        if (changed)
        {
            RenderActiveTab();
        }
    }

    private void ApplyAdaptiveChrome(SpinaAdaptiveLayout layout)
    {
        double pad = layout.GutterDip;
        ContentScroll.Padding = new Thickness(pad, 12, pad, pad);
        ContentHost.Spacing = layout.Density == SpinaDensity.Compact ? 8 : 12;
        MicToggleButton.MinHeight = 32;
        MicToggleButton.Padding = new Thickness(14, 4, 14, 4);
        if (layout.SizeClass < SpinaSizeClass.Expanded)
        {
            NavView.IsPaneOpen = false;
        }
    }

    private (double LogicalW, double LogicalH) ResizeAndFitWorkArea(int desiredLogicalW, int desiredLogicalH)
    {
        var hwnd = WindowNative.GetWindowHandle(this);
        var windowId = Win32Interop.GetWindowIdFromWindow(hwnd);
        var appWindow = AppWindow.GetFromWindowId(windowId);
        var displayArea = DisplayArea.GetFromWindowId(windowId, DisplayAreaFallback.Primary);
        double scale = GetDpiForWindow(hwnd) / 96.0;
        if (scale <= 0) scale = 1.0;

        int maxW = Math.Max(640, displayArea.WorkArea.Width);
        int maxH = Math.Max(480, displayArea.WorkArea.Height);
        int w = Math.Min((int)Math.Round(desiredLogicalW * scale), maxW);
        int h = Math.Min((int)Math.Round(desiredLogicalH * scale), maxH);
        appWindow.MoveAndResize(new RectInt32(displayArea.WorkArea.X, displayArea.WorkArea.Y, w, h));
        double logicalW = w / scale;
        double logicalH = h / scale;
        if (logicalW < SpinaAdaptive.TierSpecFor(SpinaSizeClass.Expanded).MinWidthDip)
        {
            NavView.IsPaneOpen = false;
        }
        return (logicalW, logicalH);
    }

    private void SyncNavSelection()
    {
        _suppressNav = true;
        NavView.SelectedItem = _state.Tab switch
        {
            "metronome" => NavMetronome,
            "chords" => NavChords,
            "rhythms" => NavRhythms,
            "settings" => NavSettings,
            _ => NavTuner,
        };
        _suppressNav = false;
    }

    private void NavView_SelectionChanged(NavigationView sender, NavigationViewSelectionChangedEventArgs args)
    {
        if (_suppressNav) return;
        if (args.SelectedItem is NavigationViewItem item && item.Tag is string tag)
        {
            _state.Tab = tag;
            MicToggleButton.Visibility = (tag == "tuner" || _micActive) ? Visibility.Visible : Visibility.Collapsed;
            RenderActiveTab();
        }
    }

    private unsafe void StopAndReleaseWasapi()
    {
        if (_wasapiHandle != 0)
        {
            try
            {
                WasapiNative.Stop(_wasapiHandle);
                WasapiNative.Destroy(_wasapiHandle);
            }
            catch (DllNotFoundException)
            {
                // Native DLL absent in off-host inspection environment.
            }
            _wasapiHandle = 0;
        }
        if (_tonusEngine != 0)
        {
            try
            {
                TonusNative.EngineFree(_tonusEngine);
            }
            catch (DllNotFoundException)
            {
                // Native DLL absent in off-host inspection environment.
            }
            _tonusEngine = 0;
        }
        _micActive = false;
    }

    private byte CurrentTemperamentByte() => _state.Temperament switch
    {
        "just" => (byte)TonusTemperament.Just,
        "pythagorean" => (byte)TonusTemperament.Pythagorean,
        "meantone" => (byte)TonusTemperament.Meantone,
        "sweetened" => (byte)TonusTemperament.Sweetened,
        _ => (byte)TonusTemperament.Equal,
    };

    private byte CurrentMetroVoiceByte() => _state.MetroVoice switch
    {
        "beep" => 1,
        "rim" => 2,
        _ => 0,
    };

    private unsafe bool EnsureAudioEngineAndWasapi(bool needCapture, out string? errorMessage)
    {
        errorMessage = null;
        if (_wasapiHandle != 0 && _tonusEngine != 0)
        {
            if (needCapture)
            {
                uint capHz = WasapiNative.DefaultCaptureRate();
                uint renHz = WasapiNative.DefaultRenderRate();
                if (capHz != 0 && renHz != 0 && capHz != renHz)
                {
                    errorMessage = $"Sample-rate mismatch: mic is {capHz} Hz, speaker is {renHz} Hz";
                    return false;
                }
                WasapiNative.SetCaptureEnabled(_wasapiHandle, 1);
                for (int i = 0; i < 40; i++)
                {
                    int st = WasapiNative.GetCaptureStatus(_wasapiHandle);
                    if (st == 0)
                    {
                        SyncEngineRuntimeConfig();
                        return true;
                    }
                    if (st < 0)
                    {
                        errorMessage = $"Microphone capture failed (code {st})";
                        return false;
                    }
                    System.Threading.Thread.Sleep(10);
                }
                WasapiNative.SetCaptureEnabled(_wasapiHandle, 0);
                errorMessage = "Microphone capture failed to start in time";
                return false;
            }
            WasapiNative.SetCaptureEnabled(_wasapiHandle, 0);
            SyncEngineRuntimeConfig();
            return true;
        }
        try
        {
            uint capRateHz = needCapture ? WasapiNative.DefaultCaptureRate() : 0;
            uint renRateHz = WasapiNative.DefaultRenderRate();
            if (needCapture && capRateHz != 0 && renRateHz != 0 && capRateHz != renRateHz)
            {
                errorMessage = $"Sample-rate mismatch: mic is {capRateHz} Hz, speaker is {renRateHz} Hz";
                return false;
            }
            uint sampleRateHz = needCapture ? capRateHz : renRateHz;
            if (sampleRateHz != 44_100 && sampleRateHz != 48_000 && sampleRateHz != 96_000)
            {
                errorMessage = sampleRateHz == 0
                    ? (needCapture ? "Unable to query Windows capture device sample rate" : "Unable to query Windows audio output device sample rate")
                    : $"Unsupported audio sample rate: {sampleRateHz} Hz (supported: 44100, 48000, 96000 Hz)";
                return false;
            }

            if (_tonusEngine == 0)
            {
                var cfg = new TonusEngineConfig
                {
                    SampleRateHz = sampleRateHz,
                    MaxBlockFrames = 2048,
                    A4MilliHz = (uint)Math.Clamp(Math.Round(_state.A4Hz * 1000.0), 415_000, 466_000),
                    Instrument = 0,
                    StringMaterial = 0,
                    Temperament = CurrentTemperamentByte(),
                    RouteIsSpeaker = 1,
                };
                nint created = 0;
                var status = TonusNative.EngineNew(&cfg, &created);
                if (status != TonusStatus.Ok || created == 0)
                {
                    errorMessage = $"tonus_engine_new failed ({status})";
                    return false;
                }
                _tonusEngine = created;
            }

            if (_wasapiHandle == 0)
            {
                _wasapiHandle = WasapiNative.Create(_tonusEngine);
            }
            if (_wasapiHandle == 0)
            {
                StopAndReleaseWasapi();
                errorMessage = "tonus_wasapi_create returned null";
                return false;
            }

            WasapiNative.SetCaptureEnabled(_wasapiHandle, needCapture ? 1 : 0);
            WasapiNative.SetExpectedRate(_wasapiHandle, sampleRateHz);
            int startRc = WasapiNative.Start(_wasapiHandle);
            if (startRc != 0)
            {
                StopAndReleaseWasapi();
                errorMessage = $"WASAPI start failed (code {startRc})";
                return false;
            }
            SyncEngineRuntimeConfig();
            return true;
        }
        catch (DllNotFoundException ex)
        {
            StopAndReleaseWasapi();
            errorMessage = $"Audio bridge unavailable: {ex.Message}";
            return false;
        }
        catch (Exception ex)
        {
            StopAndReleaseWasapi();
            errorMessage = $"WASAPI error: {ex.Message}";
            return false;
        }
    }

    private unsafe void SyncEngineRuntimeConfig()
    {
        if (_tonusEngine == 0) return;
        try
        {
            var rt = new TonusRuntimeConfig
            {
                A4MilliHz = (uint)Math.Clamp(Math.Round(_state.A4Hz * 1000.0), 415_000, 466_000),
                ToleranceCentiCents = (uint)Math.Clamp(Math.Round(_state.ToleranceCents * 100.0), 100, 2500),
                ChimeBlankMs = 900,
                NoiseGateRms = 0.0040f,
                ManualStringIndex = _state.AutoMode ? -1 : _state.MatchedIndex,
                Instrument = _state.CurrentPreset?.Instrument switch
                {
                    "bass" => (byte)TonusInstrument.Bass,
                    "ukulele" => (byte)TonusInstrument.Ukulele,
                    "chromatic" => (byte)TonusInstrument.Chromatic,
                    _ => (byte)TonusInstrument.Guitar,
                },
                StringMaterial = (byte)TonusStringMaterial.Steel,
                Temperament = CurrentTemperamentByte(),
                AccidentalPref = (byte)TonusAccidentalPref.Auto,
                SoundEnabled = (byte)(_state.SoundEnabled ? 1 : 0),
                RouteIsSpeaker = 1,
            };
            var strings = _state.CurrentPreset?.Strings;
            int n = Math.Min(TonusNative.MaxStrings, strings?.Count ?? 0);
            rt.NumStrings = (byte)n;
            for (int i = 0; i < n; i++)
            {
                rt.StringMidis[i] = strings![i].Midi;
            }
            TonusNative.EngineSetConfig(_tonusEngine, &rt);
        }
        catch (DllNotFoundException)
        {
            // Native DLL absent in off-host inspection environment.
        }
    }

    private unsafe void SyncMetroEngineConfig()
    {
        if (_tonusEngine == 0) return;
        try
        {
            bool isCompound = _state.SigNum == 6 && _state.SigDen == 8 && _state.Compound68;
            var mix = new TonusMixConfig
            {
                GuitarGain = 1.0f,
                MetroGain = (float)Math.Clamp(_state.MetroVolume, 0.0, 1.5),
                ChimeGain = 1.0f,
            };
            TonusNative.EngineSetMix(_tonusEngine, &mix);

            var cfg = new TonusMetroConfig
            {
                BpmMilli = (uint)Math.Clamp(_state.Bpm, 20, 300) * 1000u,
                TimeSigNum = (byte)Math.Clamp(_state.SigNum, 1, 16),
                TimeSigDen = (byte)_state.SigDen,
                Compound68 = (byte)(isCompound ? 1 : 0),
                BpmReference = (byte)(isCompound ? TonusBpmReference.DottedQuarter : TonusBpmReference.Quarter),
                Subdivision = (byte)(_state.SwingBps > 5000 && !isCompound ? 2 : 1),
                Voice = CurrentMetroVoiceByte(),
                SwingBps = (ushort)Math.Clamp(_state.SwingBps, 5000, 7500),
                TrainerEnabled = (byte)(_state.TrainerEnabled ? 1 : 0),
                TrainerBarsPerStep = 4,
                TrainerTargetBpmMilli = (uint)Math.Clamp(_state.TrainerTargetBpm, 20, 300) * 1000u,
                TrainerStepBpmMilli = 2000u,
            };
            for (int i = 0; i < 16; i++)
                cfg.Accents[i] = (byte)(i == 0 || (isCompound && i == 3) ? 2 : 1);
            TonusNative.MetroConfigure(_tonusEngine, &cfg);
        }
        catch (DllNotFoundException)
        {
            // Native DLL absent in off-host inspection environment.
        }
    }

    private unsafe void UpdateMetroUiInPlace()
    {
        if (_state.Tab != "metronome") return;
        if (_metroBarText != null)
            _metroBarText.Text = $"{_state.T("metronome", "bar", "Bar")} {_state.MetroBar}";
        if (_metroBpmText != null)
            _metroBpmText.Text = $"{_state.Bpm}";
        if (_metroBpmSlider != null && Math.Abs(_metroBpmSlider.Value - _state.Bpm) >= 0.5)
            _metroBpmSlider.Value = _state.Bpm;
        for (int i = 0; i < _metroBeatNodes.Count; i++)
        {
            bool active = _state.MetroRunning && _state.MetroBeat == i;
            var (dot, lbl) = _metroBeatNodes[i];
            dot.Background = active ? Res("TonusAccentBrightBrush") : Res("TonusSurfaceAltBrush");
            lbl.Foreground = active ? Res("TonusOnAccentBrush") : Res("TonusTextBrush");
        }
    }

    private unsafe void EnsureMetroUiTimer()
    {
        if (_metroUiTimer == null)
        {
            _metroUiTimer = DispatcherQueue.CreateTimer();
            _metroUiTimer.Tick += (_, _) =>
            {
                if (!_state.MetroRunning || !_metroAudioActive || _wasapiHandle == 0)
                {
                    _metroUiTimer.Stop();
                    return;
                }
                ulong bar = 0;
                byte beat = 0;
                uint bpmMilli = 0;
                try
                {
                    WasapiNative.GetMetroSnapshot(_wasapiHandle, &bar, &beat, &bpmMilli);
                }
                catch (DllNotFoundException)
                {
                    _metroUiTimer.Stop();
                    return;
                }
                int nextBar = (int)bar + 1;
                int nextBeat = beat;
                int nextBpm = bpmMilli >= 20_000 ? (int)Math.Clamp(bpmMilli / 1000u, 20u, 300u) : _state.Bpm;
                bool changed = nextBar != _state.MetroBar || nextBeat != _state.MetroBeat || nextBpm != _state.Bpm;
                _state.MetroBar = nextBar;
                _state.MetroBeat = nextBeat;
                if (_state.TrainerEnabled && nextBpm != _state.Bpm)
                    _state.Bpm = nextBpm;
                if (changed)
                    UpdateMetroUiInPlace();
            };
        }
        _metroUiTimer.Interval = TimeSpan.FromMilliseconds(30);
        _metroUiTimer.Start();
    }

    private unsafe void StartMetroAudioAndTimer()
    {
        if (!EnsureAudioEngineAndWasapi(needCapture: _micActive, out var err))
        {
            _state.MetroRunning = false;
            _metroAudioActive = false;
            _metroErrorMessage = err ?? "Audio output unavailable";
            return;
        }
        _metroErrorMessage = null;
        _metroAudioActive = true;
        _state.MetroRunning = true;
        SyncMetroEngineConfig();
        try { TonusNative.MetroTransport(_tonusEngine, TonusMetroCmd.Start); }
        catch (DllNotFoundException ex)
        {
            _state.MetroRunning = false;
            _metroAudioActive = false;
            _metroErrorMessage = $"Audio bridge unavailable: {ex.Message}";
            return;
        }
        EnsureMetroUiTimer();
    }

    private unsafe void StopMetroTransportAndTimer()
    {
        _metroUiTimer?.Stop();
        if (_tonusEngine != 0)
        {
            try { TonusNative.MetroTransport(_tonusEngine, TonusMetroCmd.Stop); }
            catch (DllNotFoundException) { }
        }
        _metroAudioActive = false;
        if (!_micActive)
        {
            StopAndReleaseWasapi();
        }
    }

    private unsafe void ResetMetroTransport()
    {
        _metroUiTimer?.Stop();
        _state.MetroRunning = false;
        _state.MetroBar = 1;
        _state.MetroBeat = 0;
        _state.TapTimestamps.Clear();
        _metroErrorMessage = null;
        if (_tonusEngine != 0)
        {
            try { TonusNative.MetroTransport(_tonusEngine, TonusMetroCmd.Reset); }
            catch (DllNotFoundException) { }
        }
        _metroAudioActive = false;
        if (!_micActive)
        {
            StopAndReleaseWasapi();
        }
    }

    private unsafe void MicToggleButton_Click(object sender, RoutedEventArgs e)
    {
        if (_micActive)
        {
            _micActive = false;
            _audioErrorMessage = null;
            if (_metroAudioActive && _wasapiHandle != 0)
            {
                // Immediately halt microphone capture while keeping render-only metronome audio alive.
                try { WasapiNative.SetCaptureEnabled(_wasapiHandle, 0); }
                catch (DllNotFoundException) { }
            }
            else
            {
                StopAndReleaseWasapi();
            }
            ApplyTheme();
            RenderActiveTab();
            return;
        }

        if (EnsureAudioEngineAndWasapi(needCapture: true, out var err))
        {
            _micActive = true;
            _audioErrorMessage = null;
        }
        else
        {
            _micActive = false;
            _audioErrorMessage = err;
        }

        ApplyTheme();
        RenderActiveTab();
    }

    private void RenderActiveTab()
    {
        ContentHost.Children.Clear();
        switch (_state.Tab)
        {
            case "metronome": RenderMetronome(); break;
            case "chords": RenderChords(); break;
            case "rhythms": RenderRhythms(); break;
            case "settings": RenderSettings(); break;
            default: RenderTuner(); break;
        }
    }
}
