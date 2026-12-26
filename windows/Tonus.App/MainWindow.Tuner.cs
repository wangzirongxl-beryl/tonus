using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;

namespace Tonus.App;

public sealed partial class MainWindow
{
    private void RenderTuner()
    {
        ContentHost.Children.Clear();
        var preset = _state.CurrentPreset;
        bool hasPitch = _state.SignalState == 5 && _state.FrequencyHz > 0;
        var accentBrush = !hasPitch
            ? Res("TonusMutedBrush")
            : _state.Direction == 3 ? Res("TonusAccentBrightBrush")
            : _state.Direction == 1 ? Res("TonusFlatBrush") : Res("TonusSharpBrush");

        var triggerName = preset != null ? _state.LocalizedPresetName(preset) : "Standard";
        var triggerBadge = preset != null ? _state.CompactPresetBadge(preset) : "";
        var triggerRow = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
        triggerRow.Children.Add(MakeText(triggerName, 13, true));
        if (!string.IsNullOrEmpty(triggerBadge))
            triggerRow.Children.Add(MakeText(triggerBadge, 11, true, "TonusAccentBrightBrush"));
        triggerRow.Children.Add(MakeText("▾", 12, false, "TonusMutedBrush"));
        var presetTrigger = new Button
        {
            Content = triggerRow,
            MinWidth = 180,
            MinHeight = _layout.MinTouchTargetDip,
            HorizontalAlignment = HorizontalAlignment.Left,
        };
        AutomationProperties.SetAutomationId(presetTrigger, "TuningPickerTriggerButton");
        AutomationProperties.SetName(presetTrigger, $"{triggerName} {triggerBadge}".Trim());
        presetTrigger.Click += (_, _) => ShowTuningPickerDialogAsync();

        var statusLabel = hasPitch
            ? (_state.Direction == 3 ? _state.T("tuner", "inTune", "In Tune") : _state.Direction == 1 ? _state.T("tuner", "tooLow", "Flat") : _state.T("tuner", "tooHigh", "Sharp"))
            : (_micActive ? _state.T("tuner", "listenReady", "Listening · Pluck a string") : _state.T("tuner", "micOff", "Paused"));
        var statusPill = MakeText(
            statusLabel,
            14, true, hasPitch && _state.Direction == 3 ? "TonusAccentBrightBrush" : "TonusMutedBrush");
        statusPill.VerticalAlignment = VerticalAlignment.Center;
        ContentHost.Children.Add(MakeSplitRow(presetTrigger, statusPill));

        var gaugeStack = new StackPanel { Spacing = 10 };
        gaugeStack.Children.Add(MakeSplitRow(
            MakeText($"A4 {_state.A4Hz} Hz · ±{_state.ToleranceCents:0}¢", 12, false, "TonusMutedBrush", tabular: true),
            MakeText(hasPitch ? $"{_state.FrequencyHz:0.00} Hz" : "— Hz", 12, false, "TonusMutedBrush", tabular: true)));
        gaugeStack.Children.Add(new Viewbox { Stretch = Stretch.Uniform, MaxHeight = 164, Child = BuildGaugeCanvas(hasPitch, accentBrush) });
        gaugeStack.Children.Add(BuildStrobeStrip(hasPitch, accentBrush));

        var noteRow = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 4 };
        noteRow.Children.Add(MakeText(hasPitch ? Spell(_state.DetectedMidi) : "—", 46, true, hasPitch && _state.Direction == 3 ? "TonusAccentBrightBrush" : "TonusTextBrush"));
        if (hasPitch)
            noteRow.Children.Add(new TextBlock { Text = $"{_state.DetectedMidi / 12 - 1}", FontSize = 20, Foreground = Res("TonusMutedBrush"), VerticalAlignment = VerticalAlignment.Bottom, Margin = new Thickness(0, 0, 0, 8) });
        var centsText = MakeText(hasPitch ? $"{(_state.Cents >= 0 ? "+" : "")}{_state.Cents:0.0}¢" : "— ¢", 22, true, hasPitch && _state.Direction == 3 ? "TonusAccentBrightBrush" : "TonusTextBrush", tabular: true);
        centsText.VerticalAlignment = VerticalAlignment.Center;
        gaugeStack.Children.Add(MakeSplitRow(noteRow, centsText));
        gaugeStack.Children.Add(BuildTrailCanvas());
        var leftCard = MakeCard(gaugeStack);

        var hsStack = new StackPanel { Spacing = 10 };
        var modeBtn = MakeThemedButton(_state.AutoMode ? _state.T("tuner", "autoMode", "Auto") : _state.T("tuner", "manualMode", "Manual"));
        modeBtn.Click += (_, _) => { _state.AutoMode = !_state.AutoMode; SyncEngineRuntimeConfig(); RenderTuner(); };
        var hsPhotoKind = HeadstockArtwork.ResolvePhotoKind(preset, _state.Headstock);
        var hsTitleText = preset == null
            ? _state.T("headstock", _state.Headstock, _state.Headstock)
            : preset.Instrument == "guitar" && hsPhotoKind != null
                ? _state.T("headstock", _state.Headstock, _state.Headstock)
                : _state.LocalizedInstrumentName(preset.Instrument);
        hsStack.Children.Add(MakeSplitRow(
            MakeText(hsTitleText, 14, true),
            modeBtn));
        if (preset != null)
        {
            hsStack.Children.Add(BuildHeadstockView(preset, hasPitch));
            if (preset.PairedCourses && preset.Strings.Count > 0)
                hsStack.Children.Add(BuildPairedCoursesStrip(preset));
        }
        hsStack.Children.Add(MakeSplitRow(
            MakeText(_state.T("tuner", "autoModeHelp", "Toggle automatic string detection or manual string lock"), 11, false, "TonusMutedBrush"),
            MakeText($"{_state.TunedStrings.Count}/{preset?.Strings.Count ?? 0} {_state.T("tuner", "tunedProgress", "Tuned")}", 11, true, "TonusAccentBrightBrush", tabular: true)));
        var rightCard = MakeCard(hsStack);

        if (_layout.EffectivePaneCount >= 2)
        {
            var columns = new Grid { ColumnSpacing = _layout.GutterDip };
            columns.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1.1, GridUnitType.Star) });
            columns.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(0.9, GridUnitType.Star) });
            columns.Children.Add(leftCard);
            Grid.SetColumn(rightCard, 1);
            columns.Children.Add(rightCard);
            ContentHost.Children.Add(columns);
        }
        else
        {
            var stacked = new StackPanel { Spacing = _layout.GutterDip };
            stacked.Children.Add(leftCard);
            stacked.Children.Add(rightCard);
            ContentHost.Children.Add(stacked);
        }
    }

    private Canvas BuildGaugeCanvas(bool hasPitch, Brush accentBrush)
    {
        var canvas = new Canvas { Width = 340, Height = 166 };
        double cx = 170, cy = 154, r = 122;

        var arcBg = new Polyline { Stroke = Res("TonusBorderBrush"), StrokeThickness = 10, StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round };
        for (int a = -145; a <= -35; a += 5)
        {
            double rad = a * Math.PI / 180.0;
            arcBg.Points.Add(new Point(cx + Math.Cos(rad) * r, cy + Math.Sin(rad) * r));
        }
        canvas.Children.Add(arcBg);

        double tolDeg = (_state.ToleranceCents / 50.0) * 55.0;
        var tolArc = new Polyline { Stroke = Res("TonusAccentBrightBrush"), StrokeThickness = 10, Opacity = 0.45, StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round };
        for (double a = -90 - tolDeg; a <= -90 + tolDeg; a += 1.0)
        {
            double rad = a * Math.PI / 180.0;
            tolArc.Points.Add(new Point(cx + Math.Cos(rad) * r, cy + Math.Sin(rad) * r));
        }
        canvas.Children.Add(tolArc);

        for (int tick = -50; tick <= 50; tick += 5)
        {
            double rad = (-90 + tick / 50.0 * 55.0) * Math.PI / 180.0;
            bool major = tick % 10 == 0;
            double inner = r - (major ? 16 : 8) - 4;
            double outer = r - 4;
            canvas.Children.Add(new Line
            {
                X1 = cx + Math.Cos(rad) * inner,
                Y1 = cy + Math.Sin(rad) * inner,
                X2 = cx + Math.Cos(rad) * outer,
                Y2 = cy + Math.Sin(rad) * outer,
                Stroke = tick == 0 ? Res("TonusAccentBrightBrush") : Res("TonusMutedBrush"),
                StrokeThickness = tick == 0 ? 3 : 1,
            });
            if (tick is -50 or -25 or 0 or 25 or 50)
            {
                var lbl = new TextBlock
                {
                    Text = tick > 0 ? $"+{tick}" : $"{tick}",
                    FontSize = 10,
                    Width = 28,
                    TextAlignment = TextAlignment.Center,
                    Foreground = Res("TonusMutedBrush"),
                };
                double lr = r - 34;
                Canvas.SetLeft(lbl, cx + Math.Cos(rad) * lr - 14);
                Canvas.SetTop(lbl, tick == 0 ? cy - r - 27 : cy + Math.Sin(rad) * lr - 7);
                canvas.Children.Add(lbl);
            }
        }

        double clamped = hasPitch ? Math.Clamp(_state.Cents, -50, 50) : 0;
        double nRad = (-90 + clamped / 50.0 * 55.0) * Math.PI / 180.0;
        canvas.Children.Add(new Line
        {
            X1 = cx,
            Y1 = cy - r * 0.22,
            X2 = cx + Math.Cos(nRad) * (r - 8),
            Y2 = cy + Math.Sin(nRad) * (r - 8),
            Stroke = accentBrush,
            StrokeThickness = 3.5,
            StrokeStartLineCap = PenLineCap.Round,
            StrokeEndLineCap = PenLineCap.Round,
        });
        var dot = new Ellipse { Width = 14, Height = 14, Fill = accentBrush };
        Canvas.SetLeft(dot, cx + Math.Cos(nRad) * r - 7);
        Canvas.SetTop(dot, cy + Math.Sin(nRad) * r - 7);
        canvas.Children.Add(dot);
        return canvas;
    }

    private Grid BuildStrobeStrip(bool hasPitch, Brush accentBrush)
    {
        var grid = new Grid { Height = 22, ColumnSpacing = 4 };
        for (int i = 0; i < 16; i++)
        {
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            var cell = new Border { Background = accentBrush, Opacity = hasPitch ? 0.85 : 0.16, CornerRadius = new CornerRadius(4) };
            Grid.SetColumn(cell, i);
            grid.Children.Add(cell);
        }
        return grid;
    }

    private Border BuildTrailCanvas()
    {
        var canvas = new Canvas { Width = 320, Height = 44 };
        canvas.Children.Add(new Line { X1 = 0, Y1 = 22, X2 = 320, Y2 = 22, Stroke = Res("TonusBorderBrush"), StrokeThickness = 1, StrokeDashArray = [4, 4] });
        if (_state.Trail.Count > 1)
        {
            var line = new Polyline { Stroke = Res("TonusAccentBrightBrush"), StrokeThickness = 2 };
            double dx = 320.0 / (_state.Trail.Count - 1);
            for (int i = 0; i < _state.Trail.Count; i++)
                line.Points.Add(new Point(i * dx, 22 - Math.Clamp(_state.Trail[i] / 50.0, -1, 1) * 16));
            canvas.Children.Add(line);
        }
        return new Border
        {
            Background = Res("TonusSurfaceAltBrush"),
            CornerRadius = new CornerRadius(8),
            Padding = new Thickness(4),
            Child = new Viewbox { Stretch = Stretch.Uniform, Child = canvas },
        };
    }

    private FrameworkElement BuildHeadstockView(TuningPreset preset, bool hasPitch)
    {
        if (preset.HeadstockType == "none" || preset.Strings.Count == 0)
        {
            var chrBox = new StackPanel { Spacing = 6, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 48, 0, 48) };
            chrBox.Children.Add(MakeText(_state.T("instruments", "chromatic", "Chromatic"), 18, true));
            chrBox.Children.Add(MakeText($"C – B · A4 = {_state.A4Hz} Hz", 13, false, "TonusMutedBrush", tabular: true));
            return chrBox;
        }
        var photoKind = HeadstockArtwork.ResolvePhotoKind(preset, _state.Headstock);
        if (photoKind != null)
        {
            return BuildPhotoHeadstockView(preset, photoKind, hasPitch);
        }
        return BuildExtendedHeadstockView(preset, hasPitch);
    }

    private FrameworkElement BuildPairedCoursesStrip(TuningPreset preset)
    {
        var row = new VariableSizedWrapGrid { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Center };
        for (int i = 0; i + 1 < preset.Strings.Count; i += 2)
        {
            var a = preset.Strings[i];
            var b = preset.Strings[i + 1];
            int idxA = i;
            int idxB = i + 1;
            var card = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 2, Margin = new Thickness(0, 0, 6, 4) };
            var btnA = MakeThemedButton($"{Spell(a.Midi)}{a.Midi / 12 - 1}", accent: !_state.AutoMode && _state.MatchedIndex == idxA);
            btnA.MinWidth = 36;
            btnA.Padding = new Thickness(6, 4, 6, 4);
            btnA.Click += (_, _) => { _state.AutoMode = false; _state.MatchedIndex = idxA; TriggerReferenceTone(a.Midi); SyncEngineRuntimeConfig(); RenderTuner(); };
            var btnB = MakeThemedButton($"{Spell(b.Midi)}{b.Midi / 12 - 1}", accent: !_state.AutoMode && _state.MatchedIndex == idxB);
            btnB.MinWidth = 36;
            btnB.Padding = new Thickness(6, 4, 6, 4);
            btnB.Click += (_, _) => { _state.AutoMode = false; _state.MatchedIndex = idxB; TriggerReferenceTone(b.Midi); SyncEngineRuntimeConfig(); RenderTuner(); };
            card.Children.Add(btnA);
            card.Children.Add(btnB);
            row.Children.Add(card);
        }
        return row;
    }

    private FrameworkElement BuildPhotoHeadstockView(TuningPreset preset, string kind, bool hasPitch)
    {
        const double stageW = 280.0;
        const double stageH = 375.0;
        var pegs = HeadstockArtwork.MapPhotoPegs(preset, kind, _state.LeftHanded);
        double dialSize = HeadstockArtwork.DialDiameter(kind);

        var stage = new Canvas { Width = stageW, Height = stageH };
        var photo = new Image
        {
            Width = stageW,
            Height = stageH,
            Stretch = Stretch.UniformToFill,
            Source = new Microsoft.UI.Xaml.Media.Imaging.BitmapImage(new Uri($"ms-appx:///Assets/Headstocks/headstock_{kind}.jpg")),
            IsHitTestVisible = false,
            RenderTransformOrigin = new Point(0.5, 0.5),
        };
        if (_state.LeftHanded)
        {
            photo.RenderTransform = new ScaleTransform { ScaleX = -1, ScaleY = 1 };
        }
        stage.Children.Add(photo);

        var vignette = new Border
        {
            Width = stageW,
            Height = stageH,
            IsHitTestVisible = false,
            Background = new RadialGradientBrush
            {
                Center = new Point(0.5, 0.48),
                GradientOrigin = new Point(0.5, 0.48),
                RadiusX = 0.65,
                RadiusY = 0.65,
                GradientStops =
                {
                    new GradientStop { Color = AppColor("TonusVignetteClearColor"), Offset = 0.56 },
                    new GradientStop { Color = AppColor("TonusVignetteEdgeColor"), Offset = 1.0 },
                },
            },
        };
        stage.Children.Add(vignette);

        foreach (var peg in pegs)
        {
            bool isSelected = !_state.AutoMode && _state.MatchedIndex == peg.Index;
            bool isMatched = hasPitch && _state.MatchedIndex == peg.Index;
            bool isTuned = _state.TunedStrings.Contains(peg.Def.Id);
            if (isSelected || isMatched)
            {
                var haloBrush = (isMatched && _state.Direction == 3)
                    ? Res("TonusAccentBrightBrush")
                    : isMatched
                        ? Res("TonusFlatBrush")
                        : AppBrush("TonusStudioHaloIdleBrush");
                var halo = new Ellipse
                {
                    Width = 28,
                    Height = 28,
                    Stroke = haloBrush,
                    StrokeThickness = 2.5,
                    IsHitTestVisible = false,
                };
                Canvas.SetLeft(halo, stageW * peg.Point.PostX / 100.0 - 14);
                Canvas.SetTop(halo, stageH * peg.Point.PostY / 100.0 - 14);
                stage.Children.Add(halo);
            }

            var fill = _a11y.HighContrast
                ? (isMatched || isSelected ? Res("TonusAccentBrush") : Res("TonusSurfaceAltBrush"))
                : (isMatched && _state.Direction == 3)
                    ? Res("TonusAccentBrightBrush")
                    : isMatched
                        ? Res("TonusFlatBrush")
                        : isSelected
                            ? AppBrush("TonusDialSelectedFillBrush")
                            : AppBrush("TonusDialIdleFillBrush");
            var stroke = _a11y.HighContrast
                ? (isMatched || isSelected || isTuned ? Res("TonusAccentBrightBrush") : Res("TonusBorderBrush"))
                : isMatched
                    ? Res("TonusAccentBrightBrush")
                    : isTuned
                        ? Res("TonusAccentBrush")
                        : isSelected
                            ? AppBrush("TonusDialSelectedFillBrush")
                            : AppBrush("TonusDialIdleStrokeBrush");
            var fg = _a11y.HighContrast
                ? (isMatched || isSelected ? Res("TonusOnAccentBrush") : Res("TonusButtonTextBrush"))
                : (isMatched && _state.Direction != 3)
                    ? AppBrush("TonusOnFlatTextBrush")
                    : (isMatched || isSelected)
                        ? AppBrush("TonusDialActiveTextBrush")
                        : isTuned
                            ? Res("TonusAccentBrightBrush")
                            : AppBrush("TonusDialIdleTextBrush");

            var noteText = PegDisplayNote(preset, peg.Def);
            var btn = new Button
            {
                Content = noteText,
                Width = dialSize,
                Height = dialSize,
                MinWidth = 0,
                MinHeight = 0,
                Padding = new Thickness(0),
                FontSize = noteText.Length > 1 ? 12 : 14,
                FontWeight = Microsoft.UI.Text.FontWeights.Bold,
                CornerRadius = new CornerRadius(dialSize / 2.0),
                Background = fill,
                BorderBrush = stroke,
                BorderThickness = new Thickness(isMatched || isSelected ? (_a11y.HighContrast ? 3.0 : 2.5) : (isTuned && _a11y.HighContrast) ? 2.5 : 1.5),
                Foreground = fg,
            };
            var pegStringNum = peg.Def.StringNumber > 0 ? peg.Def.StringNumber : preset.Strings.Count - peg.Index;
            AutomationProperties.SetName(btn, $"{noteText}, string {pegStringNum}, octave {peg.Def.Octave}");
            int captured = peg.Index;
            btn.Click += (_, _) =>
            {
                _state.AutoMode = false;
                _state.MatchedIndex = captured;
                _state.SignalState = 0;
                _state.FrequencyHz = 0;
                _state.Cents = 0;
                _state.DetectedMidi = 0;
                _state.Direction = 0;
                SyncEngineRuntimeConfig();
                RenderTuner();
            };
            Canvas.SetLeft(btn, stageW * peg.Point.KnobX / 100.0 - dialSize / 2.0);
            Canvas.SetTop(btn, stageH * peg.Point.KnobY / 100.0 - dialSize / 2.0);
            stage.Children.Add(btn);
        }

        var frame = new Border
        {
            Width = stageW,
            Height = stageH,
            Background = _a11y.HighContrast ? Res("TonusSurfaceBrush") : AppBrush(HeadstockArtwork.StudioBgResourceKey(kind)),
            CornerRadius = new CornerRadius(14),
            BorderBrush = _a11y.HighContrast ? Res("TonusBorderBrush") : AppBrush("TonusStudioFrameBorderBrush"),
            BorderThickness = new Thickness(1),
            Child = stage,
        };
        return new Viewbox
        {
            Stretch = Stretch.Uniform,
            MaxHeight = 295,
            HorizontalAlignment = HorizontalAlignment.Center,
            Child = frame,
        };
    }

    private FrameworkElement BuildExtendedHeadstockView(TuningPreset preset, bool hasPitch)
    {
        string hs = preset.HeadstockType;
        bool isBass = preset.Instrument == "bass" || preset.Instrument == "double_bass";
        bool isInline = hs is "4inline" or "5inline" or "6inline"
            || (preset.Strings.Count == 5 && hs is not "4x1" and not "3x2")
            || preset.Strings.All(s => s.Side == "left");
        bool isBanjo5 = hs == "4x1" && preset.Strings.Count == 5;
        bool isBalalaika = hs == "2x1" && preset.Strings.Count == 3;
        bool isScroll = preset.Instrument is "violin" or "viola" or "cello" or "double_bass";
        var indexed = preset.Strings.Select((s, i) => (s, i)).ToList();
        const double stageW = 280.0;
        const double stageH = 375.0;
        var stage = new Canvas { Width = stageW, Height = stageH };

        // Sculpted studio wood body (warm amber maple for bass/bowed, dark rosewood otherwise)
        double bodyL = isInline ? 98 : isScroll ? 82 : 66;
        double bodyW = isInline ? 102 : isScroll ? 116 : 148;
        if (_state.LeftHanded && isInline) bodyL = stageW - bodyL - bodyW;
        var woodBody = new Border
        {
            Width = bodyW,
            Height = 296,
            CornerRadius = isInline
                ? (_state.LeftHanded ? new CornerRadius(48, 28, 12, 12) : new CornerRadius(28, 48, 12, 12))
                : isScroll
                    ? new CornerRadius(52, 52, 12, 12)
                    : isBalalaika
                        ? new CornerRadius(6, 6, 12, 12)
                        : new CornerRadius(22, 22, 12, 12),
            Background = AppAnyBrush(isBass || isScroll ? "TonusMapleWoodBrush" : "TonusRosewoodWoodBrush"),
            BorderBrush = AppBrush("TonusWoodBindingBrush"),
            BorderThickness = new Thickness(2),
        };
        Canvas.SetLeft(woodBody, bodyL);
        Canvas.SetTop(woodBody, 34);
        stage.Children.Add(woodBody);

        if (_state.Headstock == "classical" && !isInline && !isScroll && !isBalalaika)
        {
            foreach (double sx in new[] { 92.0, 152.0 })
            {
                var slot = new Border { Width = 36, Height = 132, CornerRadius = new CornerRadius(8), Background = Res("TonusSlotRecessBrush"), BorderBrush = AppBrush("TonusWoodBindingBrush"), BorderThickness = new Thickness(1) };
                Canvas.SetLeft(slot, sx);
                Canvas.SetTop(slot, 82);
                stage.Children.Add(slot);
            }
        }

        double nutY = 326;
        double nutL = bodyL + 6;
        double nutW = bodyW - 12;
        int count = preset.Strings.Count;

        var leftAsc = indexed.Where(x => isInline || x.s.Side == "left").OrderBy(x => isInline ? x.i : x.s.Position).ToList();
        var rightAsc = isInline ? [] : indexed.Where(x => x.s.Side != "left").OrderBy(x => x.s.Position).ToList();

        for (int i = 0; i < count; i++)
        {
            var s = preset.Strings[i];
            double frac = count <= 1 ? 0.5 : (_state.LeftHanded ? count - 1 - i : i) / (double)(count - 1);
            double xNut = nutL + 12 + frac * Math.Max(1, nutW - 24);
            double xPost, yPost, xKnob;
            if (isBanjo5 && i == 0)
            {
                xPost = _state.LeftHanded ? 182 : 98;
                xKnob = _state.LeftHanded ? 236 : 44;
                yPost = 286;
            }
            else if (isInline)
            {
                double t = count <= 1 ? 0.5 : i / (double)(count - 1);
                double px = 118 + t * 24;
                xPost = _state.LeftHanded ? stageW - px : px;
                xKnob = _state.LeftHanded ? stageW - (56 + t * 18) : (56 + t * 18);
                yPost = 292 - t * 226;
            }
            else if (s.Side == "left")
            {
                int li = Math.Max(0, leftAsc.FindIndex(x => x.i == i));
                double t = leftAsc.Count <= 1 ? 0.5 : li / (double)(leftAsc.Count - 1);
                xPost = _state.LeftHanded ? 182 : 98;
                xKnob = _state.LeftHanded ? 236 : 44;
                yPost = (count >= 10 ? 286 : 264) - t * (count >= 10 ? 222 : 176);
            }
            else
            {
                int ri = Math.Max(0, rightAsc.FindIndex(x => x.i == i));
                double t = rightAsc.Count <= 1 ? 0.5 : ri / (double)(rightAsc.Count - 1);
                xPost = _state.LeftHanded ? 98 : 182;
                xKnob = _state.LeftHanded ? 44 : 236;
                yPost = (count >= 10 ? 286 : 264) - t * (count >= 10 ? 222 : 176);
            }

            bool isSelected = !_state.AutoMode && _state.MatchedIndex == i;
            bool isMatched = hasPitch && _state.MatchedIndex == i;
            bool isTuned = _state.TunedStrings.Contains(s.Id);
            var strBrush = isMatched
                ? Res("TonusAccentBrightBrush")
                : isTuned
                    ? Res("TonusAccentBrush")
                    : AppBrush(s.Gauge >= 4 ? "TonusBronzeStringBrush" : "TonusSteelStringBrush");
            stage.Children.Add(new Line { X1 = xNut, Y1 = nutY, X2 = xPost, Y2 = yPost, Stroke = strBrush, StrokeThickness = Math.Max(1.4, s.Gauge * 0.45) + (isMatched ? 1 : 0) });

            // Chrome tuning post + center cap
            var postOuter = new Ellipse { Width = 18, Height = 18, Fill = AppBrush("TonusChromePostOuterBrush"), Stroke = AppBrush("TonusChromePostInnerBrush"), StrokeThickness = 1.5 };
            Canvas.SetLeft(postOuter, xPost - 9);
            Canvas.SetTop(postOuter, yPost - 9);
            stage.Children.Add(postOuter);
            var postInner = new Ellipse { Width = 8, Height = 8, Fill = isMatched ? Res("TonusAccentBrightBrush") : AppBrush("TonusChromePostInnerBrush") };
            Canvas.SetLeft(postInner, xPost - 4);
            Canvas.SetTop(postInner, yPost - 4);
            stage.Children.Add(postInner);

            if (isSelected || isMatched)
            {
                var halo = new Ellipse
                {
                    Width = 28,
                    Height = 28,
                    Stroke = (isMatched && _state.Direction == 3) ? Res("TonusAccentBrightBrush") : isMatched ? Res("TonusFlatBrush") : AppBrush("TonusStudioHaloIdleBrush"),
                    StrokeThickness = 2.5,
                    IsHitTestVisible = false,
                };
                Canvas.SetLeft(halo, xPost - 14);
                Canvas.SetTop(halo, yPost - 14);
                stage.Children.Add(halo);
            }

            // Floating note-letter dial
            var noteText = PegDisplayNote(preset, s);
            double dialSize = count >= 10 ? 30 : count >= 7 ? 34 : 40;
            var btn = new Button
            {
                Content = noteText,
                Width = dialSize,
                Height = dialSize,
                MinWidth = 0,
                MinHeight = 0,
                Padding = new Thickness(0),
                FontSize = noteText.Length >= 3 ? 10 : noteText.Length > 1 ? 12 : 14,
                FontWeight = Microsoft.UI.Text.FontWeights.Bold,
                CornerRadius = new CornerRadius(dialSize / 2.0),
                Background = _a11y.HighContrast
                    ? (isMatched || isSelected ? Res("TonusAccentBrush") : Res("TonusSurfaceAltBrush"))
                    : (isMatched && _state.Direction == 3)
                        ? Res("TonusAccentBrightBrush")
                        : isMatched
                            ? Res("TonusFlatBrush")
                            : isSelected
                                ? AppBrush("TonusDialSelectedFillBrush")
                                : AppBrush("TonusDialIdleFillBrush"),
                BorderBrush = _a11y.HighContrast
                    ? (isMatched || isSelected || isTuned ? Res("TonusAccentBrightBrush") : Res("TonusBorderBrush"))
                    : isMatched
                        ? Res("TonusAccentBrightBrush")
                        : isTuned
                            ? Res("TonusAccentBrush")
                            : isSelected
                                ? AppBrush("TonusDialSelectedFillBrush")
                                : AppBrush("TonusDialIdleStrokeBrush"),
                BorderThickness = new Thickness(isMatched || isSelected ? (_a11y.HighContrast ? 3.0 : 2.5) : (isTuned && _a11y.HighContrast) ? 2.5 : 1.5),
                Foreground = _a11y.HighContrast
                    ? (isMatched || isSelected ? Res("TonusOnAccentBrush") : Res("TonusButtonTextBrush"))
                    : (isMatched && _state.Direction != 3)
                        ? AppBrush("TonusOnFlatTextBrush")
                        : (isMatched || isSelected)
                            ? AppBrush("TonusDialActiveTextBrush")
                            : isTuned
                                ? Res("TonusAccentBrightBrush")
                                : AppBrush("TonusDialIdleTextBrush"),
            };
            var extStringNum = s.StringNumber > 0 ? s.StringNumber : preset.Strings.Count - i;
            AutomationProperties.SetName(btn, $"{noteText}, string {extStringNum}, octave {s.Octave}");
            int captured = i;
            btn.Click += (_, _) =>
            {
                _state.AutoMode = false;
                _state.MatchedIndex = captured;
                _state.SignalState = 0;
                _state.FrequencyHz = 0;
                _state.Cents = 0;
                _state.DetectedMidi = 0;
                _state.Direction = 0;
                SyncEngineRuntimeConfig();
                RenderTuner();
            };
            Canvas.SetLeft(btn, xKnob - dialSize / 2.0);
            Canvas.SetTop(btn, yPost - dialSize / 2.0);
            stage.Children.Add(btn);
        }

        // Bone nut bar
        var nut = new Border { Width = nutW, Height = 10, CornerRadius = new CornerRadius(3), Background = AppAnyBrush("TonusBoneNutBrush") };
        Canvas.SetLeft(nut, nutL);
        Canvas.SetTop(nut, nutY - 5);
        stage.Children.Add(nut);

        var frame = new Border
        {
            Width = stageW,
            Height = stageH,
            Background = _a11y.HighContrast ? Res("TonusSurfaceBrush") : AppBrush(isBass ? "TonusStudioBassBrush" : "TonusStudioMinimalBrush"),
            CornerRadius = new CornerRadius(14),
            BorderBrush = _a11y.HighContrast ? Res("TonusBorderBrush") : AppBrush("TonusStudioFrameBorderBrush"),
            BorderThickness = new Thickness(1),
            Child = stage,
        };
        return new Viewbox
        {
            Stretch = Stretch.Uniform,
            MaxHeight = 295,
            HorizontalAlignment = HorizontalAlignment.Center,
            Child = frame,
        };
    }
}
