using Microsoft.UI;
using Microsoft.UI.Composition.SystemBackdrops;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Media;
using Spina.Generated;
using Tonus.Core;
using Windows.UI;
using WinRT.Interop;

namespace Tonus.App;

public sealed partial class MainWindow
{
    private static readonly string[] s_accentOverrideKeys =
    [
        "SystemAccentColor",
        "SystemAccentColorLight1",
        "SystemAccentColorLight2",
        "SystemAccentColorLight3",
        "SystemAccentColorDark1",
        "SystemAccentColorDark2",
        "SystemAccentColorDark3",
        "AccentFillColorDefaultBrush",
        "AccentFillColorSecondaryBrush",
        "AccentFillColorTertiaryBrush",
        "AccentTextFillColorPrimaryBrush",
        "AccentTextFillColorSecondaryBrush",
        "AccentTextFillColorTertiaryBrush",
        "AccentControlElevationBorderBrush",
        "NavigationViewSelectionIndicatorForeground",
        "ToggleSwitchFillOn",
        "ToggleSwitchFillOnPointerOver",
        "ToggleSwitchFillOnPressed",
        "ToggleSwitchStrokeOn",
        "ToggleSwitchStrokeOnPointerOver",
        "ToggleSwitchStrokeOnPressed",
        "ToggleSwitchKnobFillOn",
        "ToggleSwitchKnobFillOnPointerOver",
        "ToggleSwitchKnobFillOnPressed",
        "SliderTrackValueFill",
        "SliderTrackValueFillPointerOver",
        "SliderTrackValueFillPressed",
        "SliderThumbBackground",
        "SliderThumbBackgroundPointerOver",
        "SliderThumbBackgroundPressed",
        "SliderInnerThumbBackground",
    ];

    private static SolidColorBrush AppBrush(string key) => (SolidColorBrush)Application.Current.Resources[key];
    private static Brush AppAnyBrush(string key) => (Brush)Application.Current.Resources[key];
    private static Color AppColor(string key) => (Color)Application.Current.Resources[key];

    private string ThemeResourcePrefix() => _state.Theme switch
    {
        "amber" => "TonusAmber",
        "paper" => "TonusPaper",
        "cobalt" => "TonusCobalt",
        _ => "TonusEmerald",
    };

    private bool IsMicaActive() => !_a11y.HighContrast && MicaController.IsSupported();

    private void EnsureSystemBackdrop()
    {
        if (IsMicaActive())
        {
            if (SystemBackdrop is not MicaBackdrop)
            {
                SystemBackdrop = new MicaBackdrop { Kind = MicaKind.Base };
            }
        }
        else if (SystemBackdrop != null)
        {
            SystemBackdrop = null;
        }
    }

    private void ClearWinUIAccentOverrides()
    {
        foreach (var dict in new ResourceDictionary[] { RootGrid.Resources, Application.Current.Resources })
        {
            foreach (var key in s_accentOverrideKeys)
            {
                dict.Remove(key);
            }
        }
    }

    private void RebuildPalette()
    {
        if (_a11y.HighContrast)
        {
            _palette = new Dictionary<string, SolidColorBrush>
            {
                ["TonusCanvasBrush"] = AppBrush("TonusCanvasBrush"),
                ["TonusSurfaceBrush"] = AppBrush("TonusSurfaceBrush"),
                ["TonusSurfaceAltBrush"] = AppBrush("TonusSurfaceAltBrush"),
                ["TonusBorderBrush"] = AppBrush("TonusBorderBrush"),
                ["TonusTextBrush"] = AppBrush("TonusTextBrush"),
                ["TonusMutedBrush"] = AppBrush("TonusMutedBrush"),
                ["TonusAccentBrush"] = AppBrush("TonusAccentBrush"),
                ["TonusAccentBrightBrush"] = AppBrush("TonusAccentBrightBrush"),
                ["TonusAccentSoftBrush"] = AppBrush("TonusAccentSoftBrush"),
                ["TonusOnAccentBrush"] = AppBrush("TonusOnAccentBrush"),
                ["TonusFlatBrush"] = AppBrush("TonusFlatBrush"),
                ["TonusSharpBrush"] = AppBrush("TonusSharpBrush"),
                ["TonusHeadstockBodyBrush"] = AppBrush("TonusHeadstockBodyBrush"),
                ["TonusHeadstockTrimBrush"] = AppBrush("TonusHeadstockTrimBrush"),
                ["TonusSlotRecessBrush"] = AppBrush("TonusSlotRecessBrush"),
            };
            return;
        }

        string p = ThemeResourcePrefix();
        _palette = new()
        {
            ["TonusCanvasBrush"] = AppBrush($"{p}CanvasBrush"),
            ["TonusSurfaceBrush"] = AppBrush($"{p}SurfaceBrush"),
            ["TonusSurfaceAltBrush"] = AppBrush($"{p}SurfaceAltBrush"),
            ["TonusBorderBrush"] = AppBrush($"{p}BorderBrush"),
            ["TonusTextBrush"] = AppBrush($"{p}TextBrush"),
            ["TonusMutedBrush"] = AppBrush($"{p}MutedBrush"),
            ["TonusAccentBrush"] = AppBrush($"{p}AccentBrush"),
            ["TonusAccentBrightBrush"] = AppBrush($"{p}AccentBrightBrush"),
            ["TonusAccentSoftBrush"] = AppBrush($"{p}AccentSoftBrush"),
            ["TonusOnAccentBrush"] = AppBrush($"{p}OnAccentBrush"),
            ["TonusFlatBrush"] = AppBrush($"{p}FlatBrush"),
            ["TonusSharpBrush"] = AppBrush($"{p}SharpBrush"),
            ["TonusHeadstockBodyBrush"] = AppBrush($"{p}HeadstockBodyBrush"),
            ["TonusHeadstockTrimBrush"] = AppBrush($"{p}HeadstockTrimBrush"),
            ["TonusSlotRecessBrush"] = AppBrush($"{p}SlotRecessBrush"),
        };
    }

    private void SyncWinUIAccentResources()
    {
        if (_a11y.HighContrast)
        {
            ClearWinUIAccentOverrides();
            return;
        }
        string p = ThemeResourcePrefix();
        var accentColor = AppColor($"{p}AccentColor");
        var brightColor = AppColor($"{p}AccentBrightColor");
        var accentBrush = AppBrush($"{p}AccentBrush");
        var brightBrush = AppBrush($"{p}AccentBrightBrush");
        var onAccentBrush = AppBrush($"{p}OnAccentBrush");

        foreach (var dict in new ResourceDictionary[] { RootGrid.Resources, Application.Current.Resources })
        {
            dict["SystemAccentColor"] = accentColor;
            dict["SystemAccentColorLight1"] = brightColor;
            dict["SystemAccentColorLight2"] = brightColor;
            dict["SystemAccentColorLight3"] = brightColor;
            dict["SystemAccentColorDark1"] = accentColor;
            dict["SystemAccentColorDark2"] = accentColor;
            dict["SystemAccentColorDark3"] = accentColor;
            dict["AccentFillColorDefaultBrush"] = accentBrush;
            dict["AccentFillColorSecondaryBrush"] = brightBrush;
            dict["AccentFillColorTertiaryBrush"] = accentBrush;
            dict["AccentTextFillColorPrimaryBrush"] = brightBrush;
            dict["AccentTextFillColorSecondaryBrush"] = brightBrush;
            dict["AccentTextFillColorTertiaryBrush"] = accentBrush;
            dict["AccentControlElevationBorderBrush"] = accentBrush;
            dict["NavigationViewSelectionIndicatorForeground"] = brightBrush;
            dict["ToggleSwitchFillOn"] = accentBrush;
            dict["ToggleSwitchFillOnPointerOver"] = brightBrush;
            dict["ToggleSwitchFillOnPressed"] = accentBrush;
            dict["ToggleSwitchStrokeOn"] = accentBrush;
            dict["ToggleSwitchStrokeOnPointerOver"] = brightBrush;
            dict["ToggleSwitchStrokeOnPressed"] = accentBrush;
            dict["ToggleSwitchKnobFillOn"] = onAccentBrush;
            dict["ToggleSwitchKnobFillOnPointerOver"] = onAccentBrush;
            dict["ToggleSwitchKnobFillOnPressed"] = onAccentBrush;
            dict["SliderTrackValueFill"] = accentBrush;
            dict["SliderTrackValueFillPointerOver"] = brightBrush;
            dict["SliderTrackValueFillPressed"] = accentBrush;
            dict["SliderThumbBackground"] = brightBrush;
            dict["SliderThumbBackgroundPointerOver"] = brightBrush;
            dict["SliderThumbBackgroundPressed"] = accentBrush;
            dict["SliderInnerThumbBackground"] = brightBrush;
        }
    }

    private Brush Res(string key) => _palette[key];

    private void ApplyTheme()
    {
        _applyingTheme = true;
        try
        {
            EnsureSystemBackdrop();
            RebuildPalette();
            SyncWinUIAccentResources();
            bool hc = _a11y.HighContrast;
            bool mica = IsMicaActive();
            if (Content is FrameworkElement root)
            {
                root.RequestedTheme = hc
                    ? ElementTheme.Default
                    : (_state.Theme == "paper" ? ElementTheme.Light : ElementTheme.Dark);
                root.FlowDirection = TonusAppState.IsRtlLang(_state.Lang) ? FlowDirection.RightToLeft : FlowDirection.LeftToRight;
                if (root is Grid g)
                {
                    g.Background = hc || !mica
                        ? Res("TonusCanvasBrush")
                        : AppBrush($"{ThemeResourcePrefix()}CanvasMicaBrush");
                }
            }
            AppTitleBar.RequestedTheme = hc
                ? ElementTheme.Default
                : (_state.Theme == "paper" ? ElementTheme.Light : ElementTheme.Dark);
            ApplyTitleBarCaptionColors();
            if (hc)
            {
                AppTitleBar.ClearValue(Control.BackgroundProperty);
                AppTitleBar.ClearValue(Control.ForegroundProperty);
            }
            else
            {
                AppTitleBar.Background = mica ? new SolidColorBrush(Colors.Transparent) : Res("TonusSurfaceBrush");
                AppTitleBar.Foreground = Res("TonusTextBrush");
            }
            string appTitle = "Tonus";
            if ((_state.I18n.TryGetValue(_state.Lang, out var i18nRoot) || _state.I18n.TryGetValue("en", out i18nRoot))
                && i18nRoot.TryGetProperty("appName", out var appNameProp)
                && appNameProp.ValueKind == System.Text.Json.JsonValueKind.String
                && !string.IsNullOrEmpty(appNameProp.GetString()))
            {
                appTitle = appNameProp.GetString()!;
            }
            AppTitleBar.Title = appTitle;

            MicToggleButton.Visibility = (_state.Tab == "tuner" || _micActive) ? Visibility.Visible : Visibility.Collapsed;
            if (hc)
            {
                MicToggleButton.ClearValue(Control.BackgroundProperty);
                MicToggleButton.ClearValue(Control.ForegroundProperty);
                MicToggleButton.ClearValue(Control.BorderBrushProperty);
            }
            else
            {
                MicToggleButton.Background = _micActive ? AppBrush("TonusStopDangerBrush") : Res("TonusAccentBrush");
                MicToggleButton.Foreground = _micActive ? AppBrush("TonusStopOnDangerBrush") : Res("TonusOnAccentBrush");
                MicToggleButton.BorderBrush = _micActive ? AppBrush("TonusStopDangerBrush") : Res("TonusAccentBrush");
            }
            var micLabel = _micActive
                ? _state.T("nav", "stopListening", "Stop")
                : _state.T("nav", "startListening", "Listen");
            MicToggleButton.Content = micLabel;
            AutomationProperties.SetName(MicToggleButton, micLabel);
            ToolTipService.SetToolTip(MicToggleButton, _audioErrorMessage);

            NavTuner.Content = _state.T("nav", "tuner", "Tuner");
            NavMetronome.Content = _state.T("nav", "metronome", "Tempo");
            NavChords.Content = _state.T("nav", "chords", "Chords");
            NavRhythms.Content = _state.T("nav", "rhythms", "Strums");
            NavSettings.Content = _state.T("nav", "settings", "Settings");
        }
        finally
        {
            _applyingTheme = false;
        }
    }

    private void ApplyTitleBarCaptionColors()
    {
        if (!AppWindowTitleBar.IsCustomizationSupported()) return;
        var hwnd = WindowNative.GetWindowHandle(this);
        var appWindow = AppWindow.GetFromWindowId(Win32Interop.GetWindowIdFromWindow(hwnd));
        var tb = appWindow.TitleBar;
        if (_a11y.HighContrast)
        {
            tb.ButtonBackgroundColor = null;
            tb.ButtonInactiveBackgroundColor = null;
            tb.ButtonForegroundColor = null;
            tb.ButtonHoverForegroundColor = null;
            tb.ButtonHoverBackgroundColor = null;
            tb.ButtonPressedForegroundColor = null;
            tb.ButtonPressedBackgroundColor = null;
            tb.ButtonInactiveForegroundColor = null;
            return;
        }
        bool isLight = _state.Theme == "paper";
        var fg = AppBrush(isLight ? "TonusCaptionLightFgBrush" : "TonusCaptionDarkFgBrush").Color;
        var inactiveFg = AppBrush(isLight ? "TonusCaptionLightInactiveFgBrush" : "TonusCaptionDarkInactiveFgBrush").Color;
        var hoverBg = AppBrush(isLight ? "TonusCaptionLightHoverBgBrush" : "TonusCaptionDarkHoverBgBrush").Color;
        tb.ButtonBackgroundColor = Colors.Transparent;
        tb.ButtonInactiveBackgroundColor = Colors.Transparent;
        tb.ButtonForegroundColor = fg;
        tb.ButtonHoverForegroundColor = fg;
        tb.ButtonHoverBackgroundColor = hoverBg;
        tb.ButtonPressedForegroundColor = fg;
        tb.ButtonPressedBackgroundColor = hoverBg;
        tb.ButtonInactiveForegroundColor = inactiveFg;
    }

    private Border MakeCard(UIElement child, bool active = false, double pad = 16) => new()
    {
        Background = Res("TonusSurfaceBrush"),
        BorderBrush = active ? Res("TonusAccentBrightBrush") : Res("TonusBorderBrush"),
        BorderThickness = new Thickness(active ? 2 : 1),
        CornerRadius = new CornerRadius(Application.Current.Resources.TryGetValue("TonusRadiusControl", out var r) && r is double d ? d : 12),
        Padding = new Thickness(pad),
        Child = child,
    };

    private Border MakeSettingsRow(string header, string? description, UIElement control)
    {
        var labels = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Spacing = 2 };
        labels.Children.Add(MakeText(header, 14, true));
        if (!string.IsNullOrEmpty(description))
            labels.Children.Add(MakeText(description, 12, false, "TonusMutedBrush"));

        bool stackVertically = _layout.SizeClass <= SpinaSizeClass.Compact
            || (_layout.SizeClass < SpinaSizeClass.Expanded && control is Panel);
        if (stackVertically)
        {
            var stack = new StackPanel { Spacing = 8 };
            stack.Children.Add(labels);
            if (control is FrameworkElement fe)
            {
                fe.HorizontalAlignment = HorizontalAlignment.Left;
            }
            stack.Children.Add(control);
            return MakeCard(stack, false, 14);
        }

        var grid = new Grid { ColumnSpacing = 12 };
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star), MinWidth = 120 });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.Children.Add(labels);

        if (control is FrameworkElement ctrlFe) ctrlFe.VerticalAlignment = VerticalAlignment.Center;
        Grid.SetColumn(control as FrameworkElement, 1);
        grid.Children.Add(control);
        return MakeCard(grid, false, 14);
    }

    private TextBlock MakeText(string text, double size = 14, bool bold = false, string brushKey = "TonusTextBrush", bool tabular = false)
    {
        var tb = new TextBlock
        {
            Text = text,
            FontSize = size,
            FontWeight = bold ? Microsoft.UI.Text.FontWeights.SemiBold : Microsoft.UI.Text.FontWeights.Normal,
            Foreground = Res(brushKey),
            TextWrapping = TextWrapping.Wrap,
        };
        if (tabular)
        {
            Typography.SetNumeralAlignment(tb, FontNumeralAlignment.Tabular);
        }
        return tb;
    }

    private Button MakeThemedButton(string content, bool accent = false)
    {
        var label = new TextBlock
        {
            Text = content,
            TextWrapping = TextWrapping.Wrap,
            TextAlignment = TextAlignment.Center,
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center,
        };
        var btn = new Button
        {
            Content = label,
            MinHeight = _layout.MinTouchTargetDip,
            Padding = new Thickness(12, 6, 12, 6),
            Background = accent ? Res("TonusAccentBrush") : Res("TonusSurfaceAltBrush"),
            Foreground = accent ? Res("TonusOnAccentBrush") : Res("TonusTextBrush"),
            BorderBrush = accent ? Res("TonusAccentBrush") : Res("TonusBorderBrush"),
            BorderThickness = new Thickness(1),
            CornerRadius = new CornerRadius(6),
        };
        AutomationProperties.SetName(btn, content);
        return btn;
    }

    private Grid MakeSplitRow(UIElement left, UIElement right)
    {
        var g = new Grid { ColumnSpacing = 8 };
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        g.Children.Add(left);
        Grid.SetColumn(right as FrameworkElement, 1);
        g.Children.Add(right);
        return g;
    }

    private string Spell(int midi)
    {
        var preset = _state.CurrentPreset;
        bool isFlat = preset?.AccidentalContext == "flats";
        return TonusTheoryHelper.SpellNote(midi, TonusAccidentalPref.Auto, isFlat ? -3 : 0, isFlat);
    }

    private string PegDisplayNote(TuningPreset preset, StringDef def)
    {
        var note = Spell(def.Midi);
        if (preset.PairedCourses || preset.Strings.Count >= 7)
            return $"{note}{def.Midi / 12 - 1}";
        return preset.Instrument == "guitar" && def.StringNumber == 1 && note == "E" ? "e" : note;
    }

    private string FormatPresetLabel(TuningPreset preset)
    {
        var name = preset.Name.Get(_state.Lang).Replace(" (Low B0)", "");
        var shortName = preset.Instrument == "bass" ? preset.ShortName.Replace("Bass ", "") : preset.ShortName;
        return name.Contains(shortName, StringComparison.OrdinalIgnoreCase) ? name : $"{name} ({shortName})";
    }
}
