using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Tonus.Core;

namespace Tonus.App;

public sealed partial class MainWindow
{
    private enum WinPickerLevel { Families, Family, CustomEditor }

    private async void ShowTuningPickerDialogAsync()
    {
        if (Content?.XamlRoot == null) return;

        WinPickerLevel level = WinPickerLevel.Families;
        string searchQuery = "";
        string selectedFamily = "guitar";
        string selectedVariant = "6-string";
        var expandedCats = new HashSet<string> { "standard" };
        string? editId = null;
        string editName = "";
        string editInst = "guitar";
        bool editPaired = false;
        var editMidis = new List<int> { 40, 45, 50, 55, 59, 64 };
        string? editError = null;
        bool confirmDelete = false;

        var dialog = new ContentDialog
        {
            XamlRoot = Content.XamlRoot,
            CloseButtonText = _state.T("customTuning", "cancel", "Close"),
            DefaultButton = ContentDialogButton.Close,
        };
        AutomationProperties.SetAutomationId(dialog, "TuningPickerDialog");

        var rootPanel = new StackPanel { Spacing = 10, MinWidth = 440, MaxHeight = 560 };
        var headerGrid = new Grid { ColumnSpacing = 8 };
        headerGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        headerGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        var backBtn = new Button { Content = "‹ " + _state.T("tuningPicker", "allInstruments", "All Instruments"), MinHeight = 36 };
        var titleBlock = new TextBlock { Style = (Style)Application.Current.Resources["SubtitleTextBlockStyle"], VerticalAlignment = VerticalAlignment.Center };
        Grid.SetColumn(titleBlock, 1);
        headerGrid.Children.Add(backBtn);
        headerGrid.Children.Add(titleBlock);
        rootPanel.Children.Add(headerGrid);

        var searchBox = new TextBox
        {
            PlaceholderText = _state.T("tuningPicker", "searchPlaceholder", "Search instruments, tunings, or notes…"),
        };
        AutomationProperties.SetName(searchBox, _state.T("tuningPicker", "searchPlaceholder", "Search tunings"));
        rootPanel.Children.Add(searchBox);

        var bodyStack = new StackPanel { Spacing = 8 };
        var scroller = new ScrollViewer
        {
            MaxHeight = 440,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            Content = bodyStack,
        };
        rootPanel.Children.Add(scroller);
        dialog.Content = rootPanel;

        void SelectAndClose(string presetId)
        {
            _state.PresetId = presetId;
            _state.TunedStrings.Clear();
            _state.MatchedIndex = 0;
            SyncEngineRuntimeConfig();
            dialog.Hide();
            RenderTuner();
        }

        void OpenFamily(string famId)
        {
            if (famId == "chromatic")
            {
                var chr = _state.Presets.FirstOrDefault(p => p.Instrument == "chromatic" || p.Id == "chromatic");
                if (chr != null) { SelectAndClose(chr.Id); return; }
            }
            selectedFamily = famId;
            level = WinPickerLevel.Family;
            var variants = _state.VariantsForFamily(famId);
            var active = _state.CurrentPreset;
            if (active != null && TonusAppState.PresetFamilyOf(active) == famId)
            {
                var v = TonusAppState.PresetVariantOf(active);
                selectedVariant = variants.Contains(v) ? v : variants.FirstOrDefault() ?? "";
                var cat = TonusAppState.PresetCategoryOf(active);
                expandedCats = cat == "standard" ? ["standard"] : ["standard", cat];
            }
            else
            {
                selectedVariant = variants.FirstOrDefault() ?? "";
                expandedCats = ["standard"];
            }
            RebuildBody();
        }

        void OpenEditor(TuningPreset? source, bool asEdit)
        {
            level = WinPickerLevel.CustomEditor;
            selectedFamily = "custom";
            confirmDelete = false;
            editError = null;
            if (source == null)
            {
                editId = null;
                editName = "";
                editInst = "guitar";
                editPaired = false;
                editMidis = [40, 45, 50, 55, 59, 64];
            }
            else if (asEdit)
            {
                editId = source.Id;
                editName = string.IsNullOrEmpty(source.Name.En) ? source.ShortName : source.Name.En;
                editInst = Array.IndexOf(TonusAppState.CustomInstrumentIds, source.Instrument) >= 0 ? source.Instrument : "guitar";
                editPaired = source.PairedCourses;
                editMidis = source.Strings.Select(s => s.Midi).ToList();
            }
            else
            {
                editId = null;
                var baseName = _state.LocalizedPresetName(source);
                editName = baseName.Length + 9 <= 80 ? $"{baseName} (Custom)" : baseName[..80];
                editInst = Array.IndexOf(TonusAppState.CustomInstrumentIds, source.Instrument) >= 0 ? source.Instrument : "guitar";
                editPaired = source.PairedCourses && source.Strings.Count is 6 or 8 or 12;
                editMidis = source.Strings.Count > 0 ? source.Strings.Select(s => s.Midi).ToList() : [40, 45, 50, 55, 59, 64];
            }
            RebuildBody();
        }

        UIElement BuildPresetRow(TuningPreset p, bool showCustomEdit)
        {
            bool isActive = p.Id == _state.PresetId;
            var rowGrid = new Grid { ColumnSpacing = 8 };
            rowGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            rowGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var leftStack = new StackPanel { Spacing = 4 };
            var nameRow = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            nameRow.Children.Add(MakeText(_state.LocalizedPresetName(p), 13, isActive));
            if (isActive) nameRow.Children.Add(MakeText("✓", 13, true, "TonusAccentBrightBrush"));
            leftStack.Children.Add(nameRow);

            var chipsHost = new VariableSizedWrapGrid { Orientation = Orientation.Horizontal, MaximumRowsOrColumns = 6 };
            if (p.PairedCourses && p.Strings.Count >= 6 && p.Strings.Count % 2 == 0)
            {
                for (int i = 0; i < p.Strings.Count; i += 2)
                {
                    var a = p.Strings[i];
                    var b = p.Strings[i + 1];
                    string txt = $"{Spell(a.Midi)}{a.Midi / 12 - 1}|{Spell(b.Midi)}{b.Midi / 12 - 1}";
                    chipsHost.Children.Add(new Border
                    {
                        Margin = new Thickness(0, 0, 4, 4),
                        Padding = new Thickness(6, 2, 6, 2),
                        CornerRadius = new CornerRadius(4),
                        Background = Res("TonusSurfaceBrush"),
                        BorderBrush = Res("TonusBorderBrush"),
                        BorderThickness = new Thickness(1),
                        Child = MakeText(txt, 11, true, tabular: true),
                    });
                }
            }
            else if (p.Strings.Count > 0)
            {
                foreach (var s in p.Strings)
                {
                    chipsHost.Children.Add(new Border
                    {
                        Margin = new Thickness(0, 0, 4, 4),
                        Padding = new Thickness(6, 2, 6, 2),
                        CornerRadius = new CornerRadius(4),
                        Background = Res("TonusSurfaceBrush"),
                        BorderBrush = Res("TonusBorderBrush"),
                        BorderThickness = new Thickness(1),
                        Child = MakeText($"{Spell(s.Midi)}{s.Midi / 12 - 1}", 11, true, tabular: true),
                    });
                }
            }
            else
            {
                chipsHost.Children.Add(MakeText("C – B", 11, false, "TonusMutedBrush"));
            }
            leftStack.Children.Add(chipsHost);

            var selectBtn = new Button
            {
                Content = leftStack,
                HorizontalAlignment = HorizontalAlignment.Stretch,
                HorizontalContentAlignment = HorizontalAlignment.Left,
                Padding = new Thickness(10, 8, 10, 8),
                Background = isActive ? Res("TonusAccentSoftBrush") : Res("TonusSurfaceAltBrush"),
                BorderBrush = isActive ? Res("TonusAccentBrightBrush") : Res("TonusBorderBrush"),
            };
            selectBtn.Click += (_, _) => SelectAndClose(p.Id);
            rowGrid.Children.Add(selectBtn);

            if (p.Instrument != "chromatic")
            {
                var actionBtn = new Button
                {
                    Content = showCustomEdit && p.IsCustom == true
                        ? _state.T("customTuning", "editTitle", "Edit")
                        : _state.T("tuningPicker", "customize", "Customize…"),
                    VerticalAlignment = VerticalAlignment.Center,
                    MinHeight = 36,
                };
                actionBtn.Click += (_, _) => OpenEditor(p, showCustomEdit && p.IsCustom == true);
                Grid.SetColumn(actionBtn, 1);
                rowGrid.Children.Add(actionBtn);
            }
            return rowGrid;
        }

        void RebuildBody()
        {
            backBtn.Visibility = level == WinPickerLevel.Families ? Visibility.Collapsed : Visibility.Visible;
            searchBox.Visibility = level == WinPickerLevel.Families ? Visibility.Visible : Visibility.Collapsed;
            bodyStack.Children.Clear();

            if (level == WinPickerLevel.CustomEditor)
            {
                titleBlock.Text = editId != null
                    ? _state.T("customTuning", "editTitle", "Edit Custom Tuning")
                    : _state.T("customTuning", "newTitle", "New Custom Tuning");

                if (!string.IsNullOrEmpty(editError))
                    bodyStack.Children.Add(MakeText(editError, 12, true, "TonusSharpBrush"));

                var nameBox = new TextBox
                {
                    Header = _state.T("customTuning", "nameLabel", "Name"),
                    PlaceholderText = _state.T("customTuning", "namePlaceholder", "e.g. Open Dsus4"),
                    MaxLength = 80,
                    Text = editName,
                };
                nameBox.TextChanged += (_, _) => { editName = nameBox.Text; editError = null; };
                bodyStack.Children.Add(nameBox);

                var metaGrid = new Grid { ColumnSpacing = 12 };
                metaGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
                metaGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

                var instCombo = new ComboBox { Header = _state.T("customTuning", "instrumentLabel", "Instrument"), HorizontalAlignment = HorizontalAlignment.Stretch };
                foreach (var inst in TonusAppState.CustomInstrumentIds)
                    instCombo.Items.Add(new ComboBoxItem { Content = _state.LocalizedInstrumentName(inst), Tag = inst });
                instCombo.SelectedIndex = Math.Max(0, Array.IndexOf(TonusAppState.CustomInstrumentIds, editInst));
                instCombo.SelectionChanged += (_, _) =>
                {
                    if (instCombo.SelectedItem is ComboBoxItem ci && ci.Tag is string tag) editInst = tag;
                };
                metaGrid.Children.Add(instCombo);

                var countPanel = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6, VerticalAlignment = VerticalAlignment.Bottom };
                var decStr = MakeThemedButton("−");
                decStr.IsEnabled = editMidis.Count > 1;
                decStr.Click += (_, _) => { if (editMidis.Count > 1) { editMidis.RemoveAt(editMidis.Count - 1); if (editMidis.Count is not (6 or 8 or 12)) editPaired = false; RebuildBody(); } };
                var incStr = MakeThemedButton("+");
                incStr.IsEnabled = editMidis.Count < 12;
                incStr.Click += (_, _) => { if (editMidis.Count < 12) { editMidis.Add(Math.Min(108, (editMidis.LastOrDefault(60)) + 4)); RebuildBody(); } };
                countPanel.Children.Add(decStr);
                countPanel.Children.Add(MakeText($"{editMidis.Count}", 14, true, tabular: true));
                countPanel.Children.Add(incStr);
                Grid.SetColumn(countPanel, 1);
                metaGrid.Children.Add(countPanel);
                bodyStack.Children.Add(metaGrid);

                if (editMidis.Count is 6 or 8 or 12)
                {
                    var pairedSwitch = new ToggleSwitch
                    {
                        Header = _state.T("customTuning", "pairedCourses", "Paired Courses"),
                        IsOn = editPaired,
                    };
                    pairedSwitch.Toggled += (_, _) => { editPaired = pairedSwitch.IsOn; RebuildBody(); };
                    bodyStack.Children.Add(pairedSwitch);
                }

                for (int idx = 0; idx < editMidis.Count; idx++)
                {
                    int captured = idx;
                    int midi = editMidis[idx];
                    var row = new Grid { ColumnSpacing = 8 };
                    row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                    row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
                    row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                    row.Children.Add(MakeText($"#{editMidis.Count - idx}", 12, false, "TonusMutedBrush", tabular: true));
                    var noteLbl = MakeText($"{Spell(midi)}{midi / 12 - 1}", 14, true, tabular: true);
                    Grid.SetColumn(noteLbl, 1);
                    row.Children.Add(noteLbl);

                    var btns = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 4 };
                    var dn = MakeThemedButton("−");
                    dn.IsEnabled = midi > 12;
                    dn.Click += (_, _) => { editMidis[captured] = Math.Max(12, editMidis[captured] - 1); RebuildBody(); };
                    var up = MakeThemedButton("+");
                    up.IsEnabled = midi < 108;
                    up.Click += (_, _) => { editMidis[captured] = Math.Min(108, editMidis[captured] + 1); RebuildBody(); };
                    var play = MakeThemedButton("▶");
                    play.Click += (_, _) => TriggerReferenceTone(midi);
                    btns.Children.Add(dn);
                    btns.Children.Add(up);
                    btns.Children.Add(play);
                    Grid.SetColumn(btns, 2);
                    row.Children.Add(btns);
                    bodyStack.Children.Add(row);
                }

                var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
                var saveBtn = MakeThemedButton(_state.T("customTuning", "saveAndTune", "Save & Tune"), accent: true);
                saveBtn.Click += (_, _) =>
                {
                    var (saved, err) = _state.BuildAndSaveCustomTuning(editId, editName, editInst, editPaired, editMidis);
                    if (saved == null)
                    {
                        editError = err ?? "Invalid custom tuning";
                        RebuildBody();
                        return;
                    }
                    SelectAndClose(saved.Id);
                };
                actions.Children.Add(saveBtn);
                if (editId != null)
                {
                    var dupBtn = MakeThemedButton(_state.T("customTuning", "duplicate", "Duplicate"));
                    dupBtn.Click += (_, _) => { editId = null; editName = $"{editName} (Copy)"; confirmDelete = false; RebuildBody(); };
                    actions.Children.Add(dupBtn);
                    var delBtn = MakeThemedButton(confirmDelete
                        ? _state.T("customTuning", "deleteConfirmTitle", "Delete Custom Tuning?")
                        : _state.T("customTuning", "delete", "Delete"));
                    delBtn.Click += (_, _) =>
                    {
                        if (!confirmDelete) { confirmDelete = true; RebuildBody(); return; }
                        var prevCopy = _state.CustomTunings.ToList();
                        _state.LoadCustomTuningsFromDisk();
                        _state.CustomTunings.RemoveAll(c => c.Id == editId);
                        if (!_state.SaveCustomTuningsToDisk(out var delErr))
                        {
                            _state.CustomTunings = prevCopy;
                            editError = delErr ?? "Failed to delete custom tuning.";
                            RebuildBody();
                            return;
                        }
                        if (_state.PresetId == editId)
                        {
                            _state.PresetId = _state.Presets.FirstOrDefault()?.Id ?? "guitar-standard";
                            _state.TunedStrings.Clear();
                            _state.MatchedIndex = -1;
                        }
                        SyncEngineRuntimeConfig();
                        level = WinPickerLevel.Family;
                        selectedFamily = "custom";
                        RebuildBody();
                        RenderTuner();
                    };
                    actions.Children.Add(delBtn);
                }
                bodyStack.Children.Add(actions);
                return;
            }

            if (level == WinPickerLevel.Family)
            {
                var fam = _state.Families.FirstOrDefault(f => f.Id == selectedFamily);
                titleBlock.Text = fam != null ? _state.LocalizedFamilyName(fam) : selectedFamily;
                if (selectedFamily == "custom")
                {
                    var newBtn = MakeThemedButton("+ " + _state.T("customTuning", "newButton", "New Custom Tuning"), accent: true);
                    newBtn.Click += (_, _) => OpenEditor(null, false);
                    bodyStack.Children.Add(newBtn);
                    if (_state.CustomTunings.Count == 0)
                    {
                        bodyStack.Children.Add(MakeText(_state.T("customTuning", "emptyTitle", "No Custom Tunings Yet"), 14, true));
                        bodyStack.Children.Add(MakeText(_state.T("customTuning", "emptyDesc", "Create a custom tuning with 1–12 strings, or customize any built-in preset."), 12, false, "TonusMutedBrush"));
                    }
                    else
                    {
                        foreach (var c in _state.CustomTunings) bodyStack.Children.Add(BuildPresetRow(c, true));
                    }
                    return;
                }

                var famPresets = _state.Presets.Where(p => TonusAppState.PresetFamilyOf(p) == selectedFamily).ToList();
                var variants = _state.VariantsForFamily(selectedFamily);
                var activeVar = variants.Contains(selectedVariant) ? selectedVariant : variants.FirstOrDefault() ?? "";
                var varPresets = string.IsNullOrEmpty(activeVar)
                    ? famPresets
                    : famPresets.Where(p => TonusAppState.PresetVariantOf(p) == activeVar).ToList();

                if (variants.Count > 1)
                {
                    var varBar = new VariableSizedWrapGrid { Orientation = Orientation.Horizontal };
                    foreach (var v in variants)
                    {
                        string capturedVar = v;
                        var btn = MakeThemedButton(_state.LocalizedVariantName(v), accent: v == activeVar);
                        btn.Margin = new Thickness(0, 0, 6, 6);
                        btn.Click += (_, _) =>
                        {
                            selectedVariant = capturedVar;
                            var active = _state.CurrentPreset;
                            expandedCats = active != null && TonusAppState.PresetVariantOf(active) == capturedVar && TonusAppState.PresetCategoryOf(active) != "standard"
                                ? ["standard", TonusAppState.PresetCategoryOf(active)]
                                : ["standard"];
                            RebuildBody();
                        };
                        varBar.Children.Add(btn);
                    }
                    bodyStack.Children.Add(varBar);
                }

                foreach (var cat in TonusAppState.CategoryOrder)
                {
                    var rows = varPresets.Where(p => TonusAppState.PresetCategoryOf(p) == cat).ToList();
                    if (rows.Count == 0) continue;
                    if (cat == "standard")
                    {
                        bodyStack.Children.Add(MakeText(_state.LocalizedCategoryName(cat), 12, true, "TonusMutedBrush"));
                        foreach (var p in rows) bodyStack.Children.Add(BuildPresetRow(p, false));
                    }
                    else
                    {
                        var expStack = new StackPanel { Spacing = 6 };
                        foreach (var p in rows) expStack.Children.Add(BuildPresetRow(p, false));
                        var expander = new Expander
                        {
                            Header = $"{_state.LocalizedCategoryName(cat)} · {rows.Count}",
                            IsExpanded = expandedCats.Contains(cat),
                            HorizontalAlignment = HorizontalAlignment.Stretch,
                            HorizontalContentAlignment = HorizontalAlignment.Stretch,
                            Content = expStack,
                        };
                        bodyStack.Children.Add(expander);
                    }
                }
                return;
            }

            titleBlock.Text = _state.T("tuningPicker", "allInstruments", "All Instruments");
            var q = searchQuery.Trim();
            if (!string.IsNullOrEmpty(q))
            {
                var matched = _state.SearchCatalogPresets(q);
                if (matched.Count == 0)
                {
                    bodyStack.Children.Add(MakeText(_state.T("tuningPicker", "noResults", "No matching tunings"), 13, false, "TonusMutedBrush"));
                }
                else
                {
                    foreach (var p in matched) bodyStack.Children.Add(BuildPresetRow(p, p.IsCustom == true));
                }
                return;
            }

            var activeFam = _state.CurrentPreset != null ? TonusAppState.PresetFamilyOf(_state.CurrentPreset) : "guitar";
            foreach (var fam in _state.Families.OrderBy(f => f.SortOrder))
            {
                int count = fam.Id == "custom" ? _state.CustomTunings.Count : _state.Presets.Count(p => TonusAppState.PresetFamilyOf(p) == fam.Id);
                string countText = fam.Id == "custom" && count == 0
                    ? _state.T("tuningPicker", "customCountEmpty", "Create your own")
                    : _state.T("tuningPicker", "presetsCount", "%d tunings").Replace("%d", count.ToString());
                bool isCurr = fam.Id == activeFam;
                string capturedId = fam.Id;
                var row = new Button
                {
                    HorizontalAlignment = HorizontalAlignment.Stretch,
                    HorizontalContentAlignment = HorizontalAlignment.Stretch,
                    MinHeight = 44,
                    Background = isCurr ? Res("TonusAccentSoftBrush") : Res("TonusSurfaceAltBrush"),
                    BorderBrush = isCurr ? Res("TonusAccentBrightBrush") : Res("TonusBorderBrush"),
                    Content = MakeSplitRow(MakeText(_state.LocalizedFamilyName(fam), 13, true), MakeText($"{countText} ›", 12, false, "TonusMutedBrush")),
                };
                row.Click += (_, _) => OpenFamily(capturedId);
                bodyStack.Children.Add(row);
            }
            bodyStack.Children.Add(MakeText(_state.T("tuningPicker", "allIncludedFooter", "All instruments & tunings included"), 11, false, "TonusMutedBrush"));
        }

        backBtn.Click += (_, _) =>
        {
            level = level == WinPickerLevel.CustomEditor ? WinPickerLevel.Family : WinPickerLevel.Families;
            if (level == WinPickerLevel.CustomEditor) selectedFamily = "custom";
            RebuildBody();
        };
        searchBox.TextChanged += (_, _) =>
        {
            searchQuery = searchBox.Text;
            RebuildBody();
        };

        RebuildBody();
        await dialog.ShowAsync();
    }

    private unsafe void TriggerReferenceTone(int midi)
    {
        if (_tonusEngine == 0) return;
        try
        {
            TonusNative.EngineTriggerPluck(_tonusEngine, (uint)midi, (byte)TonusStringMaterial.Steel);
        }
        catch (DllNotFoundException) { }
    }
}
