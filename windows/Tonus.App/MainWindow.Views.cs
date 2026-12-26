using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Spina.Generated;
using Tonus.Core;

namespace Tonus.App;

public sealed partial class MainWindow
{
    private (string On, string Off) LocalizedOnOff() => _state.Lang switch
    {
        "zh" => ("开", "关"),
        "ja" => ("オン", "オフ"),
        "es" => ("Sí", "No"),
        _ => ("On", "Off"),
    };

    private void RenderMetronome()
    {
        ContentHost.Children.Clear();
        _metroBeatNodes.Clear();
        bool isCompound68 = _state.SigNum == 6 && _state.SigDen == 8 && _state.Compound68;
        int beats = isCompound68 ? 2 : _state.SigNum;
        double sliderW = _layout.SizeClass <= SpinaSizeClass.Compact ? 132 : 168;
        var (onText, offText) = LocalizedOnOff();
        if (!string.IsNullOrEmpty(_metroErrorMessage))
        {
            ContentHost.Children.Add(MakeCard(MakeText(_metroErrorMessage, 13, true, "TonusSharpBrush"), false, 12));
        }
        var hero = new StackPanel { Spacing = 12 };
        var barText = MakeText($"{_state.T("metronome", "bar", "Bar")} {_state.MetroBar}", 13, false, "TonusMutedBrush", tabular: true);
        _metroBarText = barText;
        hero.Children.Add(MakeSplitRow(
            barText,
            MakeText($"{_state.SigNum}/{_state.SigDen}{(isCompound68 ? " [3+3]" : "")}", 13, true, "TonusAccentBrightBrush", tabular: true)));

        var bpmText = MakeText($"{_state.Bpm}", 56, true, tabular: true);
        _metroBpmText = bpmText;
        var bpmRow = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 20, HorizontalAlignment = HorizontalAlignment.Center };
        var dec = MakeThemedButton("−");
        dec.Width = _layout.MinTouchTargetDip;
        dec.Height = _layout.MinTouchTargetDip;
        AutomationProperties.SetName(dec, _state.T("metronome", "decreaseBpm", "Decrease BPM"));
        dec.Click += (_, _) => { _state.Bpm = Math.Max(20, _state.Bpm - 1); SyncMetroEngineConfig(); RenderMetronome(); };
        var inc = MakeThemedButton("+");
        inc.Width = _layout.MinTouchTargetDip;
        inc.Height = _layout.MinTouchTargetDip;
        AutomationProperties.SetName(inc, _state.T("metronome", "increaseBpm", "Increase BPM"));
        inc.Click += (_, _) => { _state.Bpm = Math.Min(300, _state.Bpm + 1); SyncMetroEngineConfig(); RenderMetronome(); };
        bpmRow.Children.Add(dec);
        bpmRow.Children.Add(bpmText);
        bpmRow.Children.Add(inc);
        hero.Children.Add(bpmRow);

        var slider = new Slider { Minimum = 20, Maximum = 300, Value = _state.Bpm };
        AutomationProperties.SetName(slider, "BPM");
        _metroBpmSlider = slider;
        slider.ValueChanged += (_, e) =>
        {
            int next = (int)Math.Round(e.NewValue);
            if (next == _state.Bpm) return;
            _state.Bpm = next;
            bpmText.Text = $"{_state.Bpm}";
            SyncMetroEngineConfig();
        };
        hero.Children.Add(slider);

        var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 10, HorizontalAlignment = HorizontalAlignment.Center };
        var toggle = MakeThemedButton(
            _state.MetroRunning
                ? _state.T("metronome", "stop", "Stop")
                : _state.T("metronome", "start", "Start"),
            accent: true);
        toggle.MinWidth = 96;
        toggle.Click += (_, _) =>
        {
            if (_state.MetroRunning)
            {
                _state.MetroRunning = false;
                StopMetroTransportAndTimer();
            }
            else
            {
                StartMetroAudioAndTimer();
            }
            RenderMetronome();
        };
        var tap = MakeThemedButton(_state.T("metronome", "tap", "Tap"));
        tap.Click += (_, _) =>
        {
            long nowMs = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
            _state.TapTimestamps.RemoveAll(t => nowMs - t > 2500);
            _state.TapTimestamps.Add(nowMs);
            if (_state.TapTimestamps.Count >= 2)
            {
                double total = 0;
                for (int i = 1; i < _state.TapTimestamps.Count; i++)
                    total += _state.TapTimestamps[i] - _state.TapTimestamps[i - 1];
                double avgMs = total / (_state.TapTimestamps.Count - 1);
                if (avgMs > 100)
                {
                    _state.Bpm = Math.Clamp((int)Math.Round(60_000.0 / avgMs), 20, 300);
                    SyncMetroEngineConfig();
                    RenderMetronome();
                }
            }
        };
        var reset = MakeThemedButton(_state.T("metronome", "resetTimer", "Reset"));
        reset.Click += (_, _) => { ResetMetroTransport(); RenderMetronome(); };
        actions.Children.Add(toggle);
        actions.Children.Add(tap);
        actions.Children.Add(reset);
        hero.Children.Add(actions);
        ContentHost.Children.Add(MakeCard(hero));

        var dots = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 16, HorizontalAlignment = HorizontalAlignment.Center };
        for (int i = 0; i < beats; i++)
        {
            bool active = _state.MetroRunning && _state.MetroBeat == i;
            var dotLbl = new TextBlock
            {
                Text = $"{i + 1}",
                Foreground = active ? Res("TonusOnAccentBrush") : Res("TonusTextBrush"),
                FontWeight = Microsoft.UI.Text.FontWeights.Bold,
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment = VerticalAlignment.Center,
            };
            var dot = new Border
            {
                Width = _layout.MinTouchTargetDip,
                Height = _layout.MinTouchTargetDip,
                CornerRadius = new CornerRadius(_layout.MinTouchTargetDip / 2.0),
                Background = active ? Res("TonusAccentBrightBrush") : Res("TonusSurfaceAltBrush"),
                BorderBrush = Res("TonusBorderBrush"),
                BorderThickness = new Thickness(1),
                Child = dotLbl,
            };
            _metroBeatNodes.Add((dot, dotLbl));
            dots.Children.Add(dot);
        }
        ContentHost.Children.Add(MakeCard(dots, false, 12));

        // Signature selector row
        var sigRow = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        foreach (var (num, den, lbl) in new[] { (2, 4, "2/4"), (3, 4, "3/4"), (4, 4, "4/4"), (6, 8, "6/8") })
        {
            bool selected = _state.SigNum == num && _state.SigDen == den;
            var btn = MakeThemedButton(lbl, accent: selected);
            int cn = num, cd = den;
            btn.Click += (_, _) =>
            {
                _state.SigNum = cn;
                _state.SigDen = cd;
                _state.Compound68 = cn == 6 && cd == 8;
                _state.MetroBeat = 0;
                SyncMetroEngineConfig();
                RenderMetronome();
            };
            sigRow.Children.Add(btn);
        }
        ContentHost.Children.Add(MakeSettingsRow(_state.T("metronome", "signature", "Signature"), null, sigRow));

        if (_state.SigNum == 6 && _state.SigDen == 8)
        {
            var compoundToggle = new ToggleSwitch
            {
                IsOn = _state.Compound68,
                OnContent = onText,
                OffContent = offText,
            };
            compoundToggle.Toggled += (_, _) => { _state.Compound68 = compoundToggle.IsOn; _state.MetroBeat = 0; SyncMetroEngineConfig(); RenderMetronome(); };
            ContentHost.Children.Add(MakeSettingsRow(
                _state.T("metronome", "compound68", "6/8 Compound [3+3]"),
                _state.T("metronome", "subLockedCompound", "Count 2 dotted-quarter beats per bar"),
                compoundToggle));
        }

        // Click kit & Volume
        var kitCombo = new ComboBox { MinWidth = 128, MinHeight = _layout.MinTouchTargetDip };
        var voices = new[]
        {
            ("wood", _state.T("metronome", "soundWood", "Wood")),
            ("beep", _state.T("metronome", "soundDigital", "Beep")),
            ("rim", _state.T("metronome", "soundRim", "Rim")),
        };
        foreach (var (vk, vl) in voices)
            kitCombo.Items.Add(new ComboBoxItem { Content = vl, Tag = vk });
        kitCombo.SelectedIndex = Math.Max(0, Array.FindIndex(voices, v => v.Item1 == _state.MetroVoice));
        kitCombo.SelectionChanged += (_, _) =>
        {
            if (kitCombo.SelectedItem is ComboBoxItem ci && ci.Tag is string vk)
            {
                _state.MetroVoice = vk;
                SyncMetroEngineConfig();
            }
        };
        ContentHost.Children.Add(MakeSettingsRow(_state.T("metronome", "sound", "Click"), null, kitCombo));

        var volPct = MakeText($"{(int)Math.Round(_state.MetroVolume * 100)}%", 13, true, "TonusAccentBrightBrush", tabular: true);
        var volSlider = new Slider { Minimum = 0, Maximum = 100, Value = Math.Round(_state.MetroVolume * 100), Width = sliderW };
        AutomationProperties.SetName(volSlider, _state.T("practice", "metroVolume", "Click Vol"));
        volSlider.ValueChanged += (_, e) =>
        {
            _state.MetroVolume = Math.Clamp(e.NewValue / 100.0, 0, 1);
            volPct.Text = $"{(int)Math.Round(e.NewValue)}%";
            SyncMetroEngineConfig();
        };
        var volPanel = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 10, VerticalAlignment = VerticalAlignment.Center };
        volPanel.Children.Add(volSlider);
        volPanel.Children.Add(volPct);
        ContentHost.Children.Add(MakeSettingsRow(_state.T("practice", "metroVolume", "Click Vol"), null, volPanel));

        // Interactive Swing slider — disabled with N/A (6/8) label when 6/8 Compound is active
        var swingPct = MakeText(
            isCompound68 ? "N/A (6/8)" : $"{_state.SwingBps / 100}%",
            13,
            true,
            isCompound68 ? "TonusMutedBrush" : "TonusAccentBrightBrush",
            tabular: true);
        var swingSlider = new Slider
        {
            Minimum = 50,
            Maximum = 75,
            Value = Math.Clamp(_state.SwingBps / 100.0, 50, 75),
            Width = sliderW,
            IsEnabled = !isCompound68,
        };
        AutomationProperties.SetName(swingSlider, _state.T("metronome", "swing", "Swing"));
        swingSlider.ValueChanged += (_, e) =>
        {
            if (isCompound68) return;
            _state.SwingBps = (int)Math.Round(e.NewValue) * 100;
            swingPct.Text = $"{(int)Math.Round(e.NewValue)}%";
            SyncMetroEngineConfig();
        };
        var swingPanel = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 10, VerticalAlignment = VerticalAlignment.Center };
        swingPanel.Children.Add(swingSlider);
        swingPanel.Children.Add(swingPct);
        ContentHost.Children.Add(MakeSettingsRow(_state.T("metronome", "swing", "Swing"), null, swingPanel));

        var trainerToggle = new ToggleSwitch
        {
            IsOn = _state.TrainerEnabled,
            OnContent = onText,
            OffContent = offText,
        };
        trainerToggle.Toggled += (_, _) =>
        {
            _state.TrainerEnabled = trainerToggle.IsOn;
            SyncMetroEngineConfig();
            RenderMetronome();
        };
        ContentHost.Children.Add(MakeSettingsRow(
            _state.T("metronome", "trainer", "BPM Ramp Trainer"),
            $"{_state.T("metronome", "target", "Target")} {_state.TrainerTargetBpm} BPM",
            trainerToggle));
        if (_state.TrainerEnabled)
        {
            var tgtLabel = MakeText($"{_state.TrainerTargetBpm} BPM", 13, true, "TonusAccentBrightBrush", tabular: true);
            var tgtSlider = new Slider { Minimum = 40, Maximum = 300, Value = Math.Clamp(_state.TrainerTargetBpm, 40, 300), Width = sliderW };
            AutomationProperties.SetName(tgtSlider, _state.T("metronome", "target", "Target BPM"));
            tgtSlider.ValueChanged += (_, e) =>
            {
                _state.TrainerTargetBpm = (int)Math.Round(e.NewValue);
                tgtLabel.Text = $"{_state.TrainerTargetBpm} BPM";
                SyncMetroEngineConfig();
            };
            var tgtPanel = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 10, VerticalAlignment = VerticalAlignment.Center };
            tgtPanel.Children.Add(tgtSlider);
            tgtPanel.Children.Add(tgtLabel);
            ContentHost.Children.Add(MakeSettingsRow(_state.T("metronome", "target", "Target BPM"), null, tgtPanel));
        }
    }

    private void RenderChords()
    {
        ContentHost.Children.Clear();
        var capoRow = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
        var dec = MakeThemedButton("−");
        dec.Click += (_, _) => { _state.CapoFret = Math.Max(0, _state.CapoFret - 1); RenderChords(); };
        var inc = MakeThemedButton("+");
        inc.Click += (_, _) => { _state.CapoFret = Math.Min(7, _state.CapoFret + 1); RenderChords(); };
        capoRow.Children.Add(dec);
        var capoLbl = MakeText($"{_state.T("chords", "capo", "Capo")} {_state.CapoFret}", 14, true);
        capoLbl.VerticalAlignment = VerticalAlignment.Center;
        capoRow.Children.Add(capoLbl);
        capoRow.Children.Add(inc);
        ContentHost.Children.Add(MakeSplitRow(MakeText(_state.T("nav", "chords", "Chords"), 20, true), capoRow));

        int cols = _layout.SizeClass switch
        {
            SpinaSizeClass.Cover => 1,
            SpinaSizeClass.Compact => 2,
            SpinaSizeClass.MediumFold => 2,
            _ => 3,
        };
        var grid = new Grid { ColumnSpacing = 10, RowSpacing = 10 };
        for (int c = 0; c < cols; c++) grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        int rows = (int)Math.Ceiling(_state.Chords.Count / (double)cols);
        for (int r = 0; r < rows; r++) grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });

        for (int i = 0; i < _state.Chords.Count; i++)
        {
            var ch = _state.Chords[i];
            var sounded = TonusTheoryHelper.TransposeChordName(ch.Name, _state.CapoFret);
            var cardBody = new StackPanel { Spacing = 6 };
            var hdr = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            hdr.Children.Add(MakeText(ch.Name, 15, true));
            if (_state.CapoFret > 0)
                hdr.Children.Add(MakeText($"→ {sounded}", 13, true, "TonusAccentBrightBrush"));
            cardBody.Children.Add(hdr);
            cardBody.Children.Add(new Viewbox { Stretch = Stretch.Uniform, MaxHeight = 128, Child = BuildChordCanvas(ch) });
            cardBody.Children.Add(MakeText(ch.Tip.Get(_state.Lang), 11, false, "TonusMutedBrush"));

            var card = MakeCard(cardBody, ch.Id == _state.SelectedChordId, 12);
            Grid.SetRow(card, i / cols);
            Grid.SetColumn(card, i % cols);
            grid.Children.Add(card);
        }
        ContentHost.Children.Add(grid);
    }

    private Canvas BuildChordCanvas(ChordDef ch)
    {
        int sCount = Math.Max(4, ch.Frets.Count);
        var canvas = new Canvas { Width = 140, Height = 136 };
        double left = 26, top = 20, gw = 102, gh = 106;
        double sDx = gw / Math.Max(1, sCount - 1);
        double fDy = gh / 4.0;
        bool showNut = ch.BaseFret <= 1;

        canvas.Children.Add(new Line { X1 = left, Y1 = top, X2 = left + gw, Y2 = top, Stroke = Res("TonusTextBrush"), StrokeThickness = showNut ? 4 : 1 });
        if (!showNut)
        {
            var fl = MakeText($"{ch.BaseFret}fr", 10, false, "TonusMutedBrush");
            Canvas.SetLeft(fl, 0);
            Canvas.SetTop(fl, top + fDy * 0.25);
            canvas.Children.Add(fl);
        }
        for (int f = 1; f <= 4; f++)
            canvas.Children.Add(new Line { X1 = left, Y1 = top + f * fDy, X2 = left + gw, Y2 = top + f * fDy, Stroke = Res("TonusBorderBrush"), StrokeThickness = 1 });
        for (int s = 0; s < sCount; s++)
            canvas.Children.Add(new Line { X1 = left + s * sDx, Y1 = top, X2 = left + s * sDx, Y2 = top + gh, Stroke = Res("TonusBorderBrush"), StrokeThickness = 1 });

        if (ch.Barre != null)
        {
            int rel = Math.Clamp(ch.Barre.Fret - ch.BaseFret + 1, 1, 4);
            var bar = new Border
            {
                Width = (ch.Barre.ToStringIndex - ch.Barre.FromString) * sDx + 10,
                Height = 14,
                CornerRadius = new CornerRadius(7),
                Background = Res("TonusAccentBrush"),
                Opacity = 0.45,
            };
            Canvas.SetLeft(bar, left + ch.Barre.FromString * sDx - 5);
            Canvas.SetTop(bar, top + (rel - 0.5) * fDy - 7);
            canvas.Children.Add(bar);
        }

        for (int s = 0; s < ch.Frets.Count; s++)
        {
            int fret = ch.Frets[s];
            double x = left + s * sDx;
            if (fret < 0)
            {
                var xMark = MakeText("×", 11, false, "TonusMutedBrush");
                Canvas.SetLeft(xMark, x - 4);
                Canvas.SetTop(xMark, 2);
                canvas.Children.Add(xMark);
            }
            else if (fret == 0)
            {
                var open = new Ellipse { Width = 8, Height = 8, Stroke = Res("TonusAccentBrightBrush"), StrokeThickness = 1.5 };
                Canvas.SetLeft(open, x - 4);
                Canvas.SetTop(open, 6);
                canvas.Children.Add(open);
            }
            else
            {
                int rel = Math.Clamp(fret - ch.BaseFret + 1, 1, 4);
                var dot = new Ellipse { Width = 14, Height = 14, Fill = Res("TonusAccentBrightBrush") };
                Canvas.SetLeft(dot, x - 7);
                Canvas.SetTop(dot, top + (rel - 0.5) * fDy - 7);
                canvas.Children.Add(dot);
            }
        }
        return canvas;
    }

    private void RenderRhythms()
    {
        ContentHost.Children.Clear();
        foreach (var p in _state.Rhythms)
        {
            bool playing = _state.RhythmPlaying && _state.SelectedRhythmId == p.Id;
            var stack = new StackPanel { Spacing = 8 };
            var title = new StackPanel();
            title.Children.Add(MakeText(p.Name.Get(_state.Lang), 15, true));
            title.Children.Add(MakeText(p.Subtitle.Get(_state.Lang), 12, false, "TonusMutedBrush"));

            var right = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, VerticalAlignment = VerticalAlignment.Center };
            right.Children.Add(MakeText($"{p.TimeSigNum}/{p.TimeSigDen} · {p.Bpm:0} BPM", 12, false, "TonusMutedBrush", tabular: true));
            var playBtn = MakeThemedButton(
                playing
                    ? _state.T("practice", "stop", "Stop")
                    : _state.T("practice", "play", "Play"),
                accent: playing);
            string pid = p.Id;
            playBtn.Click += (_, _) =>
            {
                if (_state.RhythmPlaying && _state.SelectedRhythmId == pid) { _state.RhythmPlaying = false; _state.RhythmActiveStep = -1; }
                else { _state.SelectedRhythmId = pid; _state.RhythmPlaying = true; _state.RhythmActiveStep = 0; }
                RenderRhythms();
            };
            right.Children.Add(playBtn);
            if (_layout.SizeClass <= SpinaSizeClass.Compact)
            {
                stack.Children.Add(title);
                stack.Children.Add(right);
            }
            else
            {
                stack.Children.Add(MakeSplitRow(title, right));
            }

            int maxCols = (p.Steps.Count > 8 && _layout.SizeClass < SpinaSizeClass.Wide) ? 8 : Math.Max(1, p.Steps.Count);
            var stepsHost = new StackPanel { Spacing = 6 };
            for (int rowStart = 0; rowStart < p.Steps.Count; rowStart += maxCols)
            {
                int rowCount = Math.Min(maxCols, p.Steps.Count - rowStart);
                var steps = new Grid { ColumnSpacing = 4 };
                for (int c = 0; c < rowCount; c++)
                {
                    int i = rowStart + c;
                    steps.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
                    bool active = playing && _state.RhythmActiveStep == i;
                    var displayType = p.Steps[i].Type == "P" ? "p" : p.Steps[i].Type;
                    var slot = new Border
                    {
                        Background = active ? Res("TonusAccentSoftBrush") : Res("TonusSurfaceAltBrush"),
                        BorderBrush = active ? Res("TonusAccentBrightBrush") : Res("TonusBorderBrush"),
                        BorderThickness = new Thickness(active ? 2 : 1),
                        CornerRadius = new CornerRadius(8),
                        MinHeight = 56,
                        Child = new StackPanel
                        {
                            VerticalAlignment = VerticalAlignment.Center,
                            HorizontalAlignment = HorizontalAlignment.Center,
                            Children =
                            {
                                MakeText(p.Steps[i].Label, 11, false, "TonusMutedBrush"),
                                MakeText(displayType, 15, true, active ? "TonusAccentBrightBrush" : "TonusTextBrush"),
                            },
                        },
                    };
                    Grid.SetColumn(slot, c);
                    steps.Children.Add(slot);
                }
                stepsHost.Children.Add(steps);
            }
            stack.Children.Add(stepsHost);
            ContentHost.Children.Add(MakeCard(stack, playing, 12));
        }
    }

    private void RenderSettings()
    {
        ContentHost.Children.Clear();
        var wrap = new StackPanel { Spacing = 8, MaxWidth = 760 };
        var langCombo = new ComboBox { MinWidth = 180, MinHeight = _layout.MinTouchTargetDip };
        foreach (var (k, lbl) in TonusAppState.SupportedLangs)
            langCombo.Items.Add(new ComboBoxItem { Content = lbl, Tag = k });
        var curLang = TonusAppState.NormalizeLang(_state.Lang);
        var langIdx = Array.FindIndex(TonusAppState.SupportedLangs, pair => pair.Code == curLang);
        langCombo.SelectedIndex = Math.Max(0, langIdx);
        langCombo.SelectionChanged += (_, _) =>
        {
            if (langCombo.SelectedItem is ComboBoxItem ci && ci.Tag is string k) { _state.Lang = k; ApplyTheme(); RenderSettings(); }
        };
        wrap.Children.Add(MakeSettingsRow(_state.T("settings", "language", "Language"), null, langCombo));

        var themeCombo = new ComboBox { MinWidth = 132, MinHeight = _layout.MinTouchTargetDip };
        foreach (var th in new[] { "emerald", "amber", "paper", "cobalt" })
            themeCombo.Items.Add(new ComboBoxItem { Content = _state.T("themes", th, th), Tag = th });
        themeCombo.SelectedIndex = Math.Max(0, Array.IndexOf(["emerald", "amber", "paper", "cobalt"], _state.Theme));
        themeCombo.SelectionChanged += (_, _) =>
        {
            if (themeCombo.SelectedItem is ComboBoxItem ci && ci.Tag is string th) { _state.Theme = th; ApplyTheme(); RenderSettings(); }
        };
        wrap.Children.Add(MakeSettingsRow(_state.T("settings", "theme", "Theme"), null, themeCombo));

        var hsCombo = new ComboBox { MinWidth = 132, MinHeight = _layout.MinTouchTargetDip };
        foreach (var hs in new[] { "acoustic", "electric", "classical", "minimal" })
            hsCombo.Items.Add(new ComboBoxItem { Content = _state.T("headstock", hs, hs), Tag = hs });
        hsCombo.SelectedIndex = Math.Max(0, Array.IndexOf(["acoustic", "electric", "classical", "minimal"], _state.Headstock));
        hsCombo.SelectionChanged += (_, _) =>
        {
            if (hsCombo.SelectedItem is ComboBoxItem ci && ci.Tag is string hs) _state.Headstock = hs;
        };
        wrap.Children.Add(MakeSettingsRow(_state.T("settings", "headstockStyle", "Headstock Style"), null, hsCombo));

        var (onText, offText) = LocalizedOnOff();
        var lhToggle = new ToggleSwitch { IsOn = _state.LeftHanded, OnContent = onText, OffContent = offText };
        lhToggle.Toggled += (_, _) => _state.LeftHanded = lhToggle.IsOn;
        wrap.Children.Add(MakeSettingsRow(_state.T("settings", "leftHandedTitle", "Left-Handed Mirror"), null, lhToggle));

        var chimeToggle = new ToggleSwitch { IsOn = _state.SoundEnabled, OnContent = onText, OffContent = offText };
        chimeToggle.Toggled += (_, _) => _state.SoundEnabled = chimeToggle.IsOn;
        wrap.Children.Add(MakeSettingsRow(_state.T("settings", "chimeTitle", "In-Tune Chime"), null, chimeToggle));

        var trainerToggle = new ToggleSwitch { IsOn = _state.TrainerEnabled, OnContent = onText, OffContent = offText };
        trainerToggle.Toggled += (_, _) => { _state.TrainerEnabled = trainerToggle.IsOn; SyncMetroEngineConfig(); };
        wrap.Children.Add(MakeSettingsRow(_state.T("metronome", "trainer", "BPM Ramp Trainer"), null, trainerToggle));

        // Interactive A4 calibration + quick presets (stacked cleanly so CJK labels never clip at 150%/200% DPI)
        var a4Label = MakeText($"{_state.A4Hz} Hz", 13, true, "TonusAccentBrightBrush", tabular: true);
        a4Label.VerticalAlignment = VerticalAlignment.Center;
        double a4SliderW = _layout.SizeClass <= SpinaSizeClass.Compact ? 132 : 164;
        var a4Slider = new Slider { Minimum = 415, Maximum = 466, Value = Math.Clamp(_state.A4Hz, 415, 466), Width = a4SliderW };
        AutomationProperties.SetName(a4Slider, _state.T("settings", "a4Title", "A4 Reference"));
        a4Slider.ValueChanged += (_, e) =>
        {
            _state.A4Hz = (int)Math.Round(e.NewValue);
            a4Label.Text = $"{_state.A4Hz} Hz";
            SyncEngineRuntimeConfig();
        };
        var a4Pills = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6, HorizontalAlignment = HorizontalAlignment.Right };
        foreach (var hz in new[] { 432, 440, 442 })
        {
            var pill = MakeThemedButton($"{hz}", accent: _state.A4Hz == hz);
            pill.MinHeight = 34;
            pill.Padding = new Thickness(10, 4, 10, 4);
            int chz = hz;
            pill.Click += (_, _) => { _state.A4Hz = chz; SyncEngineRuntimeConfig(); RenderSettings(); };
            a4Pills.Children.Add(pill);
        }
        var a4SliderRow = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 10, VerticalAlignment = VerticalAlignment.Center };
        a4SliderRow.Children.Add(a4Slider);
        a4SliderRow.Children.Add(a4Label);
        var a4Stack = new StackPanel { Spacing = 8, VerticalAlignment = VerticalAlignment.Center };
        a4Stack.Children.Add(a4Pills);
        a4Stack.Children.Add(a4SliderRow);
        wrap.Children.Add(MakeSettingsRow(_state.T("settings", "a4Title", "A4 Reference"), _state.T("settings", "a4Desc", "415–466 Hz"), a4Stack));

        // Interactive Temperament selector
        var tempCombo = new ComboBox { MinWidth = 156, MinHeight = _layout.MinTouchTargetDip };
        var temps = new[]
        {
            ("equal", _state.T("settings", "tempEqual", "Equal")),
            ("just", _state.T("settings", "tempJust", "Just")),
            ("pythagorean", _state.T("settings", "tempPythagorean", "Pythagorean")),
            ("meantone", _state.T("settings", "tempMeantone", "Meantone")),
            ("sweetened", _state.T("settings", "tempSweetened", "Sweetened")),
        };
        foreach (var (tk, tl) in temps)
            tempCombo.Items.Add(new ComboBoxItem { Content = tl, Tag = tk });
        tempCombo.SelectedIndex = Math.Max(0, Array.FindIndex(temps, t => t.Item1 == _state.Temperament));
        tempCombo.SelectionChanged += (_, _) =>
        {
            if (tempCombo.SelectedItem is ComboBoxItem ci && ci.Tag is string tk)
            {
                _state.Temperament = tk;
                SyncEngineRuntimeConfig();
            }
        };
        wrap.Children.Add(MakeSettingsRow(_state.T("settings", "temperamentTitle", "Temperament"), null, tempCombo));

        ContentHost.Children.Add(wrap);
    }
}
