import SwiftUI

/// Single source of truth for all Tonus Apple spacing, radii, sizing, and theme tokens.
/// Zero hand-rolled magic numbers live outside `DesignSystem/`.
public enum TonusMetrics {
    public static let spaceZero: CGFloat = 0
    public static let spaceXXS: CGFloat = 2
    public static let spaceXS: CGFloat = 4
    public static let spaceSM: CGFloat = 8
    public static let spaceMD: CGFloat = 12
    public static let spaceLG: CGFloat = 16
    public static let spaceXL: CGFloat = 20
    public static let spaceXXL: CGFloat = 24
    public static let spaceSection: CGFloat = 32

    public static let radiusXS: CGFloat = 6
    public static let radiusSM: CGFloat = 10
    public static let radiusControl: CGFloat = 12
    public static let radiusMD: CGFloat = 14
    public static let radiusLG: CGFloat = 18
    public static let radiusXL: CGFloat = 22
    public static let radiusPill: CGFloat = 999

    public static let hairline: CGFloat = 1
    public static let strokeThin: CGFloat = 1.5
    public static let strokeMed: CGFloat = 2.0
    public static let strokeBold: CGFloat = 3.0
    public static let strokeNeedle: CGFloat = 3.5

    public static let touchMin: CGFloat = 44
    public static let controlHeightMac: CGFloat = 30
    public static let sidebarMinWidth: CGFloat = 200
    public static let sidebarIdealWidth: CGFloat = 220
    public static let windowMinWidth: CGFloat = 980
    public static let windowMinHeight: CGFloat = 680
    public static let windowIdealWidth: CGFloat = 1180
    public static let windowIdealHeight: CGFloat = 780

    public static let sheetMinWidth: CGFloat = 480
    public static let sheetIdealWidth: CGFloat = 540
    public static let sheetMinHeight: CGFloat = 460
    public static let sheetIdealHeight: CGFloat = 560
    public static let settingsMinHeight: CGFloat = 560
    public static let settingsIdealHeight: CGFloat = 650

    public static let gaugeHeight: CGFloat = 260
    public static let gaugeStrobeHeight: CGFloat = 24
    public static let gaugeTrailHeight: CGFloat = 104
    public static let gaugeDotRadius: CGFloat = 4
    public static let gaugeCenterMarkerHeight: CGFloat = 22
    public static let gaugeTickMinor: CGFloat = 6
    public static let gaugeTickMid: CGFloat = 10
    public static let gaugeTickMajor: CGFloat = 17
    public static let gaugeInnerCentsRange: Double = 50
    public static let gaugeInnerArcFraction: Double = 0.70
    public static let gaugeCentsRange: Double = 230
    /// DSP owns the authoritative 150 ms enter / +2c exit hysteresis (`DIRECTION_EXIT_HYST_CC = 200`);
    /// keep display-layer extra hold strictly at 0 so gauge, pill, badges, and chime share one decision.
    public static let gaugeDirectionHysteresisCents: Double = 0
    public static let gaugeArcStartDeg: Double = -54
    public static let gaugeArcEndDeg: Double = 54
    public static let gaugeArcStroke: CGFloat = 12
    public static let gaugeMaxAspectRatio: CGFloat = 360.0 / 212.0
    public static let gaugeMaxWidth: CGFloat = 560
    public static let gaugeBezelRadiusFrac: CGFloat = 54.0 / 360.0
    public static let gaugeLiveAudioFloorDb: Float = -48.0
    public static let gaugeMeterFloorDb: Double = -48.0
    public static let gaugeMeterSpanDb: Double = 40.0
    public static let gaugeLedLitMarginPct: Double = 2.0
    public static let gaugeTickLabelMinSize: CGFloat = 10.5
    public static let gaugeTickLabelOuterSize: CGFloat = 10.5
    public static let gaugeTickLabelInnerSize: CGFloat = 11.5
    public static let gaugeEndMarkerMinSize: CGFloat = 13.0
    public static let gaugeEndMarkerBaseSize: CGFloat = 16.0
    public static let gaugeFlatOpticalOffsetY: CGFloat = 2.0
    public static let gaugeReadoutSideWidth: CGFloat = 100
    public static let gaugeReadoutRowHeight: CGFloat = 22
    public static let gaugeDirectionPillFontSize: CGFloat = 19.0
    public static let gaugeDirectionPillMinHeight: CGFloat = 34.0
    public static let gaugeStatusCaptionHeight: CGFloat = 18.0
    public static let gaugeStatusDotSize: CGFloat = 7.0
    public static let gaugeHeaderToArcGap: CGFloat = 16.0
    public static let gaugeFooterHeight: CGFloat = 32.0
    public static let gaugeMeterLabelHeight: CGFloat = 14.0
    public static let titlebarAppIconSize: CGFloat = 22
    public static let gaugeMicIconSize: CGFloat = 15
    public static let gaugeIconButtonSize: CGFloat = 32
    public static let gaugeIconGlyphSize: CGFloat = 15
    public static let gaugeHeroContentWidth: CGFloat = 80
    public static let gaugeNoteHeroHeight: CGFloat = 68
    public static let gaugeNoteCompactSize: CGFloat = 56
    public static let gaugePlaceholderIconSize: CGFloat = 30
    public static let gaugeIdleIconOpacity: Double = 0.35
    public static let gaugeLockBadgeSize: CGFloat = 14
    public static let gaugeLockBadgeOffsetX: CGFloat = 14
    public static let gaugeLockBadgeOffsetY: CGFloat = 2
    public static let gaugeMicLabelMaxWidth: CGFloat = 180
    public static let gaugeLedSegments: Int = 12
    public static let gaugeLedMeterWidth: CGFloat = 116
    public static let gaugeLedSpacing: CGFloat = 3
    public static let gaugeLedRadius: CGFloat = 2
    public static let gaugeLedHeight: CGFloat = 8
    public static let gaugeSpectrumBars: Int = 28
    public static let gaugePulseRingSize: CGFloat = 96
    public static let tunerSplitMinWidth: CGFloat = 680
    public static let tunerPrimaryFraction: CGFloat = 7.0 / 12.0
    public static let headstockMinColumnWidth: CGFloat = 336
    public static let noiseGateDefaultRms: Double = 0.0040
    public static let noiseGateLegacyDefaultRms: Double = 0.0012
    public static let noiseGateMinRms: Double = 0.0005
    public static let noiseGateMaxRms: Double = 0.0250
    public static let noiseGateStepRms: Double = 0.0005
    public static let noiseGateSchemaMinRms: Double = 0.0001
    public static let noiseGateSchemaMaxRms: Double = 0.0500
    public static let a4QuickPresets: [Double] = [432, 440, 442]
    public static let errorBannerDismissMinSize: CGFloat = 28

    public static let headstockMinHeight: CGFloat = 360
    public static let headstockMaxWidth: CGFloat = 280
    public static let headstockPhotoAspect: CGFloat = 896.0 / 1200.0
    public static let headstockPillMinHeight: CGFloat = 32
    public static let headstockAutoButtonSize: CGFloat = 32
    public static let headstockAutoIconSize: CGFloat = 17
    public static let headstockStyleMinHeight: CGFloat = 30
    public static let headstockAllTunedSlotHeight: CGFloat = 36
    public static let headstockNoteChipMinWidth: CGFloat = 34
    public static let headstockNoteChipFontSize: CGFloat = 14
    public static let headstockEmptyDescMaxWidth: CGFloat = 260
    public static let pegButtonSize: CGFloat = 40
    public static let pegPostHaloSize: CGFloat = 34
    public static let pegKnobRadius: CGFloat = 16
    public static let pegStemLength: CGFloat = 22
    public static let pegDialBaseDiameter: CGFloat = 64.0
    public static let pegDialOuterDiameter: CGFloat = 57.0
    public static let pegDialInnerDiameter: CGFloat = 49.0
    public static let pegDialStrokeActive: CGFloat = 3.0
    public static let pegDialStrokeTuned: CGFloat = 2.8
    public static let pegDialStrokeIdle: CGFloat = 2.0
    public static let pegDialFontMulti: CGFloat = 21.0
    public static let pegDialFontSingle: CGFloat = 27.0
    public static let pegDialSpecRadius: CGFloat = 19.0
    public static let pegDialSpecStartDeg: Double = 218.0
    public static let pegDialSpecEndDeg: Double = 322.0
    public static let pegDialShadowRadius: CGFloat = 7.0
    public static let pegDialShadowY: CGFloat = 4.0
    public static let woodNutHeight: CGFloat = 10.0
    public static let woodNutOverhang: CGFloat = 2.0
    public static let woodPostOuterR: CGFloat = 12.5
    public static let woodPostInnerR: CGFloat = 7.0
    public static let woodPostCapR: CGFloat = 5.0
    public static let woodBindingLineWidth: CGFloat = 2.2
    public static let nutHeight: CGFloat = 8
    public static let stringSpacingBase: CGFloat = 18
    public static let headstockTopOffset: CGFloat = 46
    public static let headstockBottomInset: CGFloat = 24
    public static let headstockSlotTopFrac: CGFloat = 0.20
    public static let headstockSlotHeightFrac: CGFloat = 0.44
    public static let headstockSlotWidthFrac: CGFloat = 0.14
    public static let headstockPostOffsetFrac: CGFloat = 0.20
    public static let headstockInlineStartFrac: CGFloat = 0.24
    public static let headstockInlineSlantFrac: CGFloat = 0.08
    public static let settingsMaxWidth: CGFloat = 760
    public static let settingsLabelWidth: CGFloat = 156

    public static let chordCardMinWidth: CGFloat = 206
    public static let chordDiagramWidth: CGFloat = 182
    public static let chordDiagramHeight: CGFloat = 154
    public static let chordHeroDiagramWidth: CGFloat = 278
    public static let chordHeroDiagramHeight: CGFloat = 242
    public static let chordMiniDiagramWidth: CGFloat = 140
    public static let chordMiniDiagramHeight: CGFloat = 112
    public static let chordDiagramLeftPadMini: CGFloat = 34
    public static let chordDiagramLeftPadCompact: CGFloat = 42
    public static let chordDiagramLeftPadHero: CGFloat = 50
    public static let chordDiagramRightPadMini: CGFloat = 34
    public static let chordDiagramRightPadCompact: CGFloat = 42
    public static let chordDiagramRightPadHero: CGFloat = 50
    public static let chordFretLabelGap: CGFloat = 6
    public static let chordDotSize: CGFloat = 18
    public static let chordHeroDotSize: CGFloat = 28
    public static let chordBarreHeight: CGFloat = 16
    public static let chordHeroBarreHeight: CGFloat = 24
    public static let chordNutThickness: CGFloat = 4
    public static let chordFretCount: Int = 4
    public static let chordStringHitWidth: CGFloat = 26
    public static let rootChipMinWidth: CGFloat = 34
    public static let rootChipHeight: CGFloat = 32
    public static let chordSearchMinWidth: CGFloat = 170
    public static let chordEditorPopoverWidth: CGFloat = 356
    public static let chordEditorPopoverHeight: CGFloat = 310
    public static let capoCardMinWidth: CGFloat = 148
    public static let capoClampHeight: CGFloat = 6
    public static let drillRingSize: CGFloat = 108
    public static let drillRingStroke: CGFloat = 9
    public static let drillBeatDotSize: CGFloat = 28
    public static let drillSmallBeatDotSize: CGFloat = 24
    public static let progressBarHeight: CGFloat = 7
    public static let fingerPillSize: CGFloat = 30
    public static let chordLegendDotSize: CGFloat = 16
    public static let chordInfoPanelMinWidth: CGFloat = 188
    public static let chordInfoLabelWidth: CGFloat = 56
    public static let chordCategoryMenuWidth: CGFloat = 148
    public static let pulseGlowBlur: CGFloat = 8
    public static let pulseLineMaxWidth: CGFloat = 5
    public static let keycapMinWidth: CGFloat = 20
    public static let chordsHeroPinMinHeight: CGFloat = 460
    public static let chordsHeroInlineMinWidth: CGFloat = 680
    public static let practiceDemoPinMinHeight: CGFloat = 600
    public static let practiceDemoFingerRowExtraHeight: CGFloat = 36
    public static let practiceDemoProgressionExtraHeight: CGFloat = 44
    public static let practiceDemoInlineMinWidth: CGFloat = 680
    public static let practiceDrillPinMinHeight: CGFloat = 430
    public static let practicePresetsPinMinHeight: CGFloat = 320
    public static let practiceChordTitleMinScaleFactor: CGFloat = 0.6

    public static let metroBpmSize: CGFloat = 68
    public static let metroHeroBpmSize: CGFloat = 76
    public static let metroBpmFieldMaxWidth: CGFloat = 176
    public static let metroBeatDotSize: CGFloat = 42
    public static let metroHeroBeatDotSize: CGFloat = 58
    public static let metroSubDotSize: CGFloat = 7
    public static let metroPresetBpmValues: [Int] = [60, 80, 100, 120]
    public static let metroRingSize: CGFloat = 16
    public static let metroStepperWidth: CGFloat = 44
    public static let metroControlsLabelWidth: CGFloat = 84
    public static let metroRadialSize: CGFloat = 288
    public static let metroRadialCompactSize: CGFloat = 208
    public static let metroCompactBreakpoint: CGFloat = 460
    public static let metroRadialRingThickness: CGFloat = 18
    public static let metroRadialTickRadiusOffset: CGFloat = 15
    public static let metroRadialTickLengthMinor: CGFloat = 6
    public static let metroRadialTickLengthMajor: CGFloat = 10
    public static let metroRadialGapDeg: Double = 4.0
    public static let metroRadialKnobDiameter: CGFloat = 11
    public static let metroRadialTapTargetSize: CGFloat = 34
    public static let metroRadialTrailDeg: Double = 42.0
    public static let metroRadialTrailSegments: Int = 18
    public static let metroRadialBpmWidth: CGFloat = 160
    public static let metroRadialStepperGap: CGFloat = 16
    public static let metroRadialAnchorDiameter: CGFloat = 8
    public static let metroRadialStartDeg: Double = -90.0
    public static let metroRadialFullDeg: Double = 360.0
    public static let metroRadialHalfTurnDeg: Double = 180.0
    public static let metroRadialDashOn: CGFloat = 5
    public static let metroRadialDashOff: CGFloat = 4
    public static let metroRadialTickWidth: CGFloat = 2
    public static let metroRadialExtrapolateMaxSec: Double = 0.04
    public static let metroRadialLabelGap: CGFloat = 18
    public static let metroRadialActiveBoost: CGFloat = 2.0
    public static let metroInnerPolyRadiusInset: CGFloat = 26
    public static let metroInnerPolyDotDiameter: CGFloat = 6
    public static let metroInnerPolyRingWidth: CGFloat = 1.5
    public static let metroInnerPolyLeadDiameter: CGFloat = 8
    public static let metroBeatColMinWidth: CGFloat = 58
    public static let metroBeatAccentDotSize: CGFloat = 22
    public static let metroSubToggleSize: CGFloat = 14
    public static let metroSubToggleHitSize: CGFloat = 22
    public static let metroPolyChipMinWidth: CGFloat = 44
    public static let metroGapBadgeFontSize: CGFloat = 11

    public static let noteHeroSize: CGFloat = 76
    public static let noteOctaveSize: CGFloat = 28
    public static let centsReadoutSize: CGFloat = 22
    public static let freqReadoutSize: CGFloat = 14
    public static let microFontSize: CGFloat = 11
    public static let badgeFontSize: CGFloat = 12
    public static let iconSmall: CGFloat = 14
    public static let iconMedium: CGFloat = 18
    public static let iconLarge: CGFloat = 22

    public static let rhythmSlotMinWidth: CGFloat = 48
    public static let rhythmSlotHeight: CGFloat = 72
    public static let rhythmFocusHeight: CGFloat = 98
    public static let timelineWrapMinDetailWidth: CGFloat = 920
    public static let timelineRowWrapThreshold: Int = 12
    public static let mixSliderMinWidth: CGFloat = 76
    public static let mixSliderIdealWidth: CGFloat = 104
    public static let mixVoiceMenuMinWidth: CGFloat = 72
    public static let mixPctMinWidth: CGFloat = 34
    public static let mixIconBtnSize: CGFloat = 24
    public static let defaultMetroVolume: Double = 0.65
    public static let defaultGuitarVolume: Double = 1.0
    public static let trainerHistoryCap: Int = 64
    public static let maxOutputLatencySeconds: Double = 0.35
    public static let meterBarHeight: CGFloat = 6
    public static let debugHudFontSize: CGFloat = 11
    public static let debugHudCellMinWidth: CGFloat = 72
    public static let debugHudPathMaxWidth: CGFloat = 340
    public static let opacitySubtle: Double = 0.12
    public static let opacitySoft: Double = 0.22
    public static let opacityMedium: Double = 0.45
    public static let opacityStrong: Double = 0.78

    // Pass 3: MenuBarExtra popover, Keyboard Shortcuts sheet, Tuner first-run hint & Capo toggle
    public static let menuBarPopoverWidth: CGFloat = 292
    public static let menuBarCentsBarHeight: CGFloat = 10
    public static let menuBarCentsThumbSize: CGFloat = 12
    public static let menuBarNoteSize: CGFloat = 34
    public static let menuBarNoteWidth: CGFloat = 52
    public static let menuBarBpmSize: CGFloat = 28
    public static let menuBarStepperSize: CGFloat = 26
    public static let shortcutsSheetWidth: CGFloat = 440
    public static let shortcutsSheetMinHeight: CGFloat = 360
    public static let shortcutsSheetIdealHeight: CGFloat = 416
    public static let keycapBadgeHeight: CGFloat = 24
    public static let keycapBadgeMinWidth: CGFloat = 28
    public static let tunerHintMinHeight: CGFloat = 28
    public static let capoModePickerMaxWidth: CGFloat = 186
    public static let capoPopoverWidth: CGFloat = 304
    public static let capoPopoverHeight: CGFloat = 244
    public static let capoProgressDotSize: CGFloat = 9
    public static let capoStatusCardMinHeight: CGFloat = 74

    // Wave #3260: Inactive-safe macOS switch, dynamic scroll fade, adaptive compact/AX breakpoints
    public static let toggleSwitchWidth: CGFloat = 38
    public static let toggleSwitchHeight: CGFloat = 22
    public static let toggleSwitchWidthSmall: CGFloat = 30
    public static let toggleSwitchHeightSmall: CGFloat = 17
    public static let toggleKnobInset: CGFloat = 2
    public static let toggleKnobShadowRadius: CGFloat = 1.5
    public static let toggleKnobShadowY: CGFloat = 0.5
    public static let scrollFadeWidth: CGFloat = 24
    public static let scrollOverflowEpsilon: CGFloat = 1
    public static let metroRadialMinSize: CGFloat = 160
    public static let settingsReadoutMinWidth: CGFloat = 60
    public static let settingsReadoutWideMinWidth: CGFloat = 112
    public static let iosCompactToolbarTitleMinWidth: CGFloat = 760
    public static let duoHorizontalStageMinWidth: CGFloat = 360
    public static let bpmReadoutMinWidth: CGFloat = 74
    public static let barReadoutMinWidth: CGFloat = 64
    public static let sidebarMaxWidth: CGFloat = 260
    public static let progressionStripInlineMinWidth: CGFloat = 580
    public static let toggleInactiveFillOpacity: Double = 0.90

    // Wave 2B (#3304): Grouped Tuning Picker, Custom Tuning Builder & Paired/Extended Headstocks
    public static let tuningPickerMinWidth: CGFloat = 520
    public static let tuningPickerIdealWidth: CGFloat = 600
    public static let tuningPickerMinHeight: CGFloat = 500
    public static let tuningPickerIdealHeight: CGFloat = 700
    public static let tuningPickerMacRowMinHeight: CGFloat = 34
    public static let headstockCompactNoteChipMinWidth: CGFloat = 24
    public static let headstockCompactNoteChipSpacing: CGFloat = 2
    public static let headstockCompactNoteChipPadH: CGFloat = 4
    public static let tuningPickerIconBoxSize: CGFloat = 30
    public static let tuningPickerChevronSize: CGFloat = 11
    public static let tuningChipMinWidth: CGFloat = 30
    public static let tuningChipHeight: CGFloat = 22
    public static let tuningChipFontSize: CGFloat = 11
    public static let tuningBadgeFontSize: CGFloat = 11
    public static let tuningCourseChipSpacing: CGFloat = 1
    public static let tuningCoursePillPadH: CGFloat = 5
    public static let customStringRowMinHeight: CGFloat = 40
    public static let customNoteButtonSize: CGFloat = 28
    public static let customNoteBadgeMinWidth: CGFloat = 48
    public static let customNameMaxLength: Int = 80
    public static let customMinStrings: Int = 1
    public static let customMaxStrings: Int = 12
    public static let customMinMidi: Int = 12
    public static let customMaxMidi: Int = 108
    public static let customMaxSavedCount: Int = 64
    public static let customSectionBottomPad: CGFloat = 4
    public static let tuningEmptyStateMinHeight: CGFloat = 220

    public static let pegDialPairedBaseDiameter: CGFloat = 30.0
    public static let pegDialPairedMinDiameter: CGFloat = 24.0
    public static let pegDialPairedHeightRatio: CGFloat = 0.076
    public static let pegDialPairedFontSize: CGFloat = 10.5
    public static let pegDialExtendedDiameter: CGFloat = 36.0
    public static let pegDialFourPegDiameter: CGFloat = 38.0
    public static let pegDialCustomCompactThreshold: Int = 9
    public static let woodBracketWidth: CGFloat = 1.6
    public static let woodBracketInset: CGFloat = 3.0
    public static let pairedChipGap: CGFloat = 1.0
    public static let pairedChipMinHeight: CGFloat = 30.0
    public static let pairedChipSubMinWidth: CGFloat = 26.0
    public static let pairedChipFontSize: CGFloat = 11.5
    public static let headstockBracketOpacity: Double = 0.62
    public static let headstockBanjoShelfRadius: CGFloat = 7.0
    public static let headstockScrollFinialScale: CGFloat = 0.06
    public static let headstockStringMinWidth: CGFloat = 1.1
    public static let headstockStringGaugeFactor: CGFloat = 0.48
    public static let headstockGrainCount: Int = 36
    public static let headstockGrainHeavyWidth: CGFloat = 1.4
    public static let headstockGrainLightWidth: CGFloat = 0.7
    public static let headstockShadowRadius: CGFloat = 20.0
    public static let headstockShadowY: CGFloat = 12.0
    public static let headstockVignetteStart: CGFloat = 0.56
    public static let headstockVignetteCenterY: CGFloat = 0.48
    public static let headstockVignetteRadiusFactor: CGFloat = 0.62
    public static let headstockPostHaloPulseSize: CGFloat = 40.0
    public static let headstockPressScale: CGFloat = 0.90
    public static let headstockPressDuration: Double = 0.14
    public static let headstockStyleAnimDuration: Double = 0.16
    public static let headstockPostShadowActiveRadius: CGFloat = 10.0
    public static let headstockPostShadowIdleRadius: CGFloat = 5.0
    public static let headstockDialShadowRadius: CGFloat = 12.0
    public static let headstockDialShadowOpacity: Double = 0.52
    public static let headstockDialMinScaleFactor: CGFloat = 0.72
}

public enum TonusThemeID: String, CaseIterable, Identifiable, Sendable, Codable {
    case auto
    case emerald
    case amber
    case paper
    case cobalt

    public var id: String { rawValue }

    /// Preferred SwiftUI color scheme (`nil` follows macOS/iOS system appearance).
    public var preferredColorScheme: ColorScheme? {
        switch self {
        case .auto: nil
        case .paper: .light
        case .emerald, .amber, .cobalt: .dark
        }
    }

    /// Resolves `Follow System` (`auto`) natively without collapsing to Paper/Emerald.
    public static func resolve(_ theme: TonusThemeID, systemIsDark: Bool) -> TonusThemeID {
        _ = systemIsDark
        return theme
    }

    public var prefersDark: Bool {
        self != .paper && self != .auto
    }

    public var palette: TonusPalette {
        switch self {
        case .auto:
            let accentRGB = TonusRGB(0.000, 0.478, 1.000)   // macOS/iOS default systemBlue fallback RGB
            let inTuneRGB = TonusRGB(0.204, 0.780, 0.349)   // macOS/iOS systemGreen fallback RGB for pitch interpolation
            let flatRGB = TonusRGB(1.000, 0.584, 0.000)     // macOS/iOS systemOrange fallback RGB for interpolation
            return TonusPalette(
                accent: Color.accentColor,
                accentBright: Color.accentColor,
                accentContrast: TonusSemanticColor.onAccent,
                accentSoft: Color.accentColor.opacity(0.14),
                surfaceTint: TonusSemanticColor.windowBackground,
                cardSurface: TonusSemanticColor.controlBackground,
                wellTop: TonusSemanticColor.wellBackground,
                wellBottom: TonusSemanticColor.wellBackground,
                borderSubtle: TonusSemanticColor.separator.opacity(0.65),
                borderStrong: TonusSemanticColor.separator,
                headstockBody: Color(red: 0.16, green: 0.12, blue: 0.09),
                headstockTrim: Color(red: 0.84, green: 0.76, blue: 0.58),
                flatIndicator: TonusSemanticColor.systemOrange,
                sharpIndicator: TonusSemanticColor.systemOrange,
                swatchHex: Color.accentColor,
                accentBrightRGB: accentRGB,
                inTuneRGB: inTuneRGB,
                flatIndicatorRGB: flatRGB,
                pegTunedText: TonusStudioColor.pegTunedTextLight,
                pegTunedStroke: TonusStudioColor.pegTunedTextLight,
                usesSystemAccent: true,
                cardOpacity: 1.0
            )
        case .emerald:
            let accentBrightRGB = TonusRGB(0.204, 0.827, 0.600) // #34d399
            let flatRGB = TonusRGB(0.961, 0.620, 0.043)         // #f59e0b
            return TonusPalette(
                accent: Color(red: 0.063, green: 0.725, blue: 0.506),        // #10b981
                accentBright: accentBrightRGB.color,
                accentContrast: Color(red: 0.024, green: 0.094, blue: 0.071),// #061812
                accentSoft: Color(red: 0.063, green: 0.725, blue: 0.506).opacity(0.15),
                surfaceTint: Color(red: 0.043, green: 0.055, blue: 0.075),   // #0b0e13
                cardSurface: Color(red: 0.082, green: 0.102, blue: 0.133),   // #151a22
                wellTop: Color(red: 0.035, green: 0.047, blue: 0.067),       // #090c11
                wellBottom: Color(red: 0.051, green: 0.067, blue: 0.094),    // #0d1118
                borderSubtle: Color.white.opacity(0.08),
                borderStrong: Color.white.opacity(0.16),
                headstockBody: Color(red: 0.14, green: 0.10, blue: 0.08),
                headstockTrim: Color(red: 0.84, green: 0.76, blue: 0.58),
                flatIndicator: flatRGB.color,
                sharpIndicator: flatRGB.color,
                swatchHex: Color(red: 0.063, green: 0.725, blue: 0.506),
                accentBrightRGB: accentBrightRGB,
                inTuneRGB: accentBrightRGB,
                flatIndicatorRGB: flatRGB,
                pegTunedText: accentBrightRGB.color,
                pegTunedStroke: accentBrightRGB.color,
                usesSystemAccent: false,
                cardOpacity: TonusMetrics.opacityStrong
            )
        case .amber:
            let accentBrightRGB = TonusRGB(0.949, 0.741, 0.384) // #f2bd62
            let flatRGB = TonusRGB(0.910, 0.478, 0.282)         // #e87a48
            return TonusPalette(
                accent: Color(red: 0.851, green: 0.608, blue: 0.220),        // #d99b38
                accentBright: accentBrightRGB.color,
                accentContrast: Color(red: 0.102, green: 0.067, blue: 0.020),// #1a1105
                accentSoft: Color(red: 0.851, green: 0.608, blue: 0.220).opacity(0.16),
                surfaceTint: Color(red: 0.071, green: 0.055, blue: 0.043),   // #120e0b
                cardSurface: Color(red: 0.114, green: 0.086, blue: 0.067),   // #1d1611
                wellTop: Color(red: 0.055, green: 0.039, blue: 0.031),       // #0e0a08
                wellBottom: Color(red: 0.082, green: 0.063, blue: 0.047),    // #15100c
                borderSubtle: Color(red: 0.961, green: 0.816, blue: 0.588).opacity(0.10),
                borderStrong: Color(red: 0.961, green: 0.816, blue: 0.588).opacity(0.22),
                headstockBody: Color(red: 0.22, green: 0.14, blue: 0.09),
                headstockTrim: Color(red: 0.76, green: 0.58, blue: 0.34),
                flatIndicator: flatRGB.color,
                sharpIndicator: flatRGB.color,
                swatchHex: Color(red: 0.851, green: 0.608, blue: 0.220),
                accentBrightRGB: accentBrightRGB,
                inTuneRGB: accentBrightRGB,
                flatIndicatorRGB: flatRGB,
                pegTunedText: accentBrightRGB.color,
                pegTunedStroke: accentBrightRGB.color,
                usesSystemAccent: false,
                cardOpacity: TonusMetrics.opacityStrong
            )
        case .paper:
            let accentBrightRGB = TonusRGB(0.016, 0.471, 0.341) // #047857
            let flatRGB = TonusRGB(0.851, 0.467, 0.024)         // #d97706
            return TonusPalette(
                accent: Color(red: 0.020, green: 0.588, blue: 0.412),        // #059669
                accentBright: accentBrightRGB.color,
                accentContrast: Color.white,
                accentSoft: Color(red: 0.020, green: 0.588, blue: 0.412).opacity(0.12),
                surfaceTint: Color(red: 0.933, green: 0.945, blue: 0.957),   // #eef1f4
                cardSurface: Color(red: 0.984, green: 0.988, blue: 0.992),   // #fbfcfd
                wellTop: Color(red: 0.910, green: 0.929, blue: 0.949),       // #e8edf2
                wellBottom: Color(red: 0.945, green: 0.957, blue: 0.969),    // #f1f4f7
                borderSubtle: Color(red: 0.059, green: 0.090, blue: 0.165).opacity(0.09),
                borderStrong: Color(red: 0.059, green: 0.090, blue: 0.165).opacity(0.18),
                headstockBody: Color(red: 0.22, green: 0.15, blue: 0.10),
                headstockTrim: Color(red: 0.82, green: 0.74, blue: 0.56),
                flatIndicator: flatRGB.color,
                sharpIndicator: flatRGB.color,
                swatchHex: Color(red: 0.020, green: 0.588, blue: 0.412),
                accentBrightRGB: accentBrightRGB,
                inTuneRGB: accentBrightRGB,
                flatIndicatorRGB: flatRGB,
                // Luminous emerald on dark #12211c peg dial (>= 8.5:1 WCAG contrast on light theme!)
                pegTunedText: TonusStudioColor.pegTunedTextLight,
                pegTunedStroke: TonusStudioColor.pegTunedTextLight,
                usesSystemAccent: false,
                cardOpacity: TonusMetrics.opacityStrong
            )
        case .cobalt:
            let accentBrightRGB = TonusRGB(0.404, 0.910, 0.976) // #67e8f9
            let flatRGB = TonusRGB(0.984, 0.749, 0.141)         // #fbbf24
            return TonusPalette(
                accent: Color(red: 0.133, green: 0.827, blue: 0.933),        // #22d3ee
                accentBright: accentBrightRGB.color,
                accentContrast: Color(red: 0.024, green: 0.125, blue: 0.169),// #06202b
                accentSoft: Color(red: 0.133, green: 0.827, blue: 0.933).opacity(0.15),
                surfaceTint: Color(red: 0.031, green: 0.063, blue: 0.110),   // #08101c
                cardSurface: Color(red: 0.055, green: 0.094, blue: 0.161),   // #0e1829
                wellTop: Color(red: 0.024, green: 0.043, blue: 0.078),       // #060b14
                wellBottom: Color(red: 0.043, green: 0.078, blue: 0.133),    // #0b1422
                borderSubtle: Color(red: 0.580, green: 0.773, blue: 1.000).opacity(0.10),
                borderStrong: Color(red: 0.580, green: 0.773, blue: 1.000).opacity(0.20),
                headstockBody: Color(red: 0.11, green: 0.14, blue: 0.20),
                headstockTrim: Color(red: 0.62, green: 0.72, blue: 0.86),
                flatIndicator: flatRGB.color,
                sharpIndicator: flatRGB.color,
                swatchHex: Color(red: 0.133, green: 0.827, blue: 0.933),
                accentBrightRGB: accentBrightRGB,
                inTuneRGB: accentBrightRGB,
                flatIndicatorRGB: flatRGB,
                pegTunedText: accentBrightRGB.color,
                pegTunedStroke: accentBrightRGB.color,
                usesSystemAccent: false,
                cardOpacity: TonusMetrics.opacityStrong
            )
        }
    }
}

public struct TonusRGB: Sendable, Equatable {
    public let r: Double
    public let g: Double
    public let b: Double

    public init(_ r: Double, _ g: Double, _ b: Double) {
        self.r = r
        self.g = g
        self.b = b
    }

    public var color: Color {
        Color(red: r, green: g, blue: b)
    }

    public func lerp(to other: TonusRGB, t: Double) -> TonusRGB {
        let u = max(0.0, min(1.0, t))
        return TonusRGB(
            r + (other.r - r) * u,
            g + (other.g - g) * u,
            b + (other.b - b) * u
        )
    }
}

public struct TonusPalette: Sendable {
    public let accent: Color
    public let accentBright: Color
    public let accentContrast: Color
    public let accentSoft: Color
    public let surfaceTint: Color
    public let cardSurface: Color
    public let wellTop: Color
    public let wellBottom: Color
    public let borderSubtle: Color
    public let borderStrong: Color
    public let headstockBody: Color
    public let headstockTrim: Color
    public let flatIndicator: Color
    public let sharpIndicator: Color
    public let swatchHex: Color
    public let accentBrightRGB: TonusRGB
    public let inTuneRGB: TonusRGB
    public let flatIndicatorRGB: TonusRGB
    public let pegTunedText: Color
    public let pegTunedStroke: Color
    public let usesSystemAccent: Bool
    public let cardOpacity: Double

    /// High-contrast dark ink for buttons/pills filled with `flatIndicator` amber/orange tones.
    public var onFlatIndicator: Color {
        TonusStudioColor.pegSoundingText
    }

    /// Authentic green pitch-lock color in Follow System (`.auto`), or theme accent in custom themes.
    public var inTuneColor: Color {
        usesSystemAccent ? TonusSemanticColor.systemGreen : accentBright
    }

    public var inTuneSoft: Color {
        usesSystemAccent ? TonusSemanticColor.systemGreen.opacity(TonusMetrics.opacitySubtle + 0.02) : accentSoft
    }

    public var inTuneContrast: Color {
        usesSystemAccent ? Color(red: 0.024, green: 0.094, blue: 0.071) : accentContrast
    }

    /// Smoothly interpolates pitch color across green -> lime -> amber -> coral.
    /// Uses `inTuneRGB` (system green in `.auto`) so tuning feedback stays green regardless of OS Accent Color.
    public func pitchColorRGB(cents: Double, toleranceCents: Double, inTune: Bool) -> TonusRGB {
        let absC = abs(cents.isFinite ? cents : 0)
        if inTune || absC <= toleranceCents {
            return inTuneRGB
        }
        let d = max(0.0, absC - max(0.0, toleranceCents))
        if d < 14.0 {
            return inTuneRGB.lerp(to: TonusStudioColor.pitchLimeRGB, t: d / 14.0)
        }
        if d < 36.0 {
            return TonusStudioColor.pitchLimeRGB.lerp(to: flatIndicatorRGB, t: (d - 14.0) / 22.0)
        }
        return flatIndicatorRGB.lerp(to: TonusStudioColor.pitchCoralRGB, t: min(1.0, (d - 36.0) / 54.0))
    }

    public func pitchColor(cents: Double, toleranceCents: Double, inTune: Bool) -> Color {
        pitchColorRGB(cents: cents, toleranceCents: toleranceCents, inTune: inTune).color
    }
}

/// Shared studio colors extracted verbatim from `archive/spike-pwa` headstock & gauge components.
public enum TonusStudioColor {
    public static let pegBacking = Color(red: 0.047, green: 0.059, blue: 0.078)        // #0c0f14
    public static let pegIdleFill = Color(red: 0.078, green: 0.094, blue: 0.122)       // #14181f
    public static let pegIdleStroke = Color(red: 0.886, green: 0.910, blue: 0.941).opacity(0.34)
    public static let pegIdleText = Color(red: 0.945, green: 0.961, blue: 0.976)       // #f1f5f9
    public static let pegTunedFill = Color(red: 0.051, green: 0.184, blue: 0.137)      // #0d2f23 (high contrast vs idle #14181f at 1m)
    public static let pegTunedTextLight = Color(red: 0.204, green: 0.827, blue: 0.600) // #34d399 (8.6:1 on #12211c)
    public static let pegSelectedFill = Color(red: 0.973, green: 0.980, blue: 0.988)   // #f8fafc
    public static let pegSelectedText = Color(red: 0.059, green: 0.090, blue: 0.165)   // #0f172a
    public static let pegSoundingFill = Color(red: 0.961, green: 0.620, blue: 0.043)   // #f59e0b
    public static let pegSoundingStroke = Color(red: 0.992, green: 0.902, blue: 0.541) // #fde68a
    public static let pegSoundingText = Color(red: 0.122, green: 0.075, blue: 0.008)   // #1f1302
    public static let pegSpecularArc = Color.white.opacity(0.28)
    public static let pegSpecularArcSelected = Color.white.opacity(0.55)
    public static let meterClipRose = Color(red: 0.984, green: 0.443, blue: 0.522)     // #fb7185
    public static let pitchLimeRGB = TonusRGB(0.600, 0.800, 0.360)                    // #99cc5c
    public static let pitchCoralRGB = TonusRGB(0.859, 0.369, 0.369)                   // #db5e5e
    public static let gaugeWarnGlow = Color(red: 0.961, green: 0.620, blue: 0.043).opacity(0.14)
    public static let headstockBorder = Color.white.opacity(0.10)
    public static let vignetteEdge = Color.black.opacity(0.42)
    public static let studioBgAcoustic = Color(red: 0.110, green: 0.094, blue: 0.086)  // #1c1816
    public static let studioBgClassical = Color(red: 0.078, green: 0.098, blue: 0.106) // #14191b
    public static let studioBgMinimal = Color(red: 0.075, green: 0.086, blue: 0.098)   // #131619
    public static let studioBgElectric = Color(red: 0.102, green: 0.106, blue: 0.110)  // #1a1b1c
    public static let studioBgBass = Color(red: 0.102, green: 0.106, blue: 0.110)      // #1a1b1c
    public static let studioBgUkulele = Color(red: 0.071, green: 0.082, blue: 0.094)   // #121518
    public static let woodMapleTop = Color(red: 0.808, green: 0.545, blue: 0.212)      // vintage amber maple
    public static let woodMapleMid = Color(red: 0.682, green: 0.424, blue: 0.145)
    public static let woodMapleDark = Color(red: 0.502, green: 0.294, blue: 0.090)
    public static let woodEbonyTop = Color(red: 0.157, green: 0.145, blue: 0.141)
    public static let woodEbonyMid = Color(red: 0.102, green: 0.094, blue: 0.090)
    public static let woodRosewoodTop = Color(red: 0.286, green: 0.165, blue: 0.102)
    public static let woodRosewoodMid = Color(red: 0.184, green: 0.102, blue: 0.063)
    public static let woodSpruceTop = Color(red: 0.345, green: 0.212, blue: 0.125)
    public static let woodSpruceMid = Color(red: 0.220, green: 0.133, blue: 0.078)
    public static let woodSpruceDark = Color(red: 0.118, green: 0.082, blue: 0.059)
    public static let woodBindingCream = Color(red: 0.922, green: 0.875, blue: 0.745)
    public static let nutBoneTop = Color(red: 0.945, green: 0.925, blue: 0.871)
    public static let nutBoneBot = Color(red: 0.788, green: 0.753, blue: 0.671)
    public static let chromeLight = Color(red: 0.886, green: 0.898, blue: 0.914)
    public static let chromeDark = Color(red: 0.290, green: 0.310, blue: 0.345)
    public static let bronzeString = Color(red: 0.816, green: 0.616, blue: 0.424)
    public static let steelString = Color(red: 0.847, green: 0.867, blue: 0.894)
    // Harmonized fretboard finger palette — zero collision with emerald brand/in-tune accents
    // or amber root rings; all 4 hues maintain >= 4.9:1 contrast with crisp white numerals.
    public static let fingerIndex = Color(red: 0.043, green: 0.455, blue: 0.722)   // #0B74B8 Ocean Sky
    public static let fingerMiddle = Color(red: 0.357, green: 0.333, blue: 0.839)  // #5B55D6 Indigo
    public static let fingerRing = Color(red: 0.608, green: 0.227, blue: 0.659)    // #9B3AA8 Plum
    public static let fingerPinky = Color(red: 0.788, green: 0.220, blue: 0.420)   // #C9386B Berry Rose
    public static let rootRingAmber = Color(red: 0.984, green: 0.749, blue: 0.141)
    public static let pulseGlow = Color(red: 0.992, green: 0.902, blue: 0.541)

    public static func fingerColor(_ finger: UInt8) -> Color? {
        switch finger {
        case 1: fingerIndex
        case 2: fingerMiddle
        case 3: fingerRing
        case 4: fingerPinky
        default: nil
        }
    }

    public static func fingerTextColor(_ finger: UInt8) -> Color {
        _ = finger
        return .white
    }

    public static var fingerLegendEntries: [(label: String, color: Color, textColor: Color)] {
        [
            ("1", fingerIndex, fingerTextColor(1)),
            ("2", fingerMiddle, fingerTextColor(2)),
            ("3", fingerRing, fingerTextColor(3)),
            ("4", fingerPinky, fingerTextColor(4)),
        ]
    }
}

public enum TonusSemanticColor {
    public static var windowBackground: Color {
        #if os(macOS)
        Color(nsColor: .windowBackgroundColor)
        #else
        Color(uiColor: .systemBackground)
        #endif
    }

    public static var controlBackground: Color {
        #if os(macOS)
        Color(nsColor: .controlBackgroundColor)
        #else
        Color(uiColor: .secondarySystemBackground)
        #endif
    }

    public static var wellBackground: Color {
        #if os(macOS)
        Color.primary.opacity(0.05)
        #else
        Color(uiColor: .tertiarySystemBackground)
        #endif
    }

    public static var separator: Color {
        #if os(macOS)
        Color(nsColor: .separatorColor)
        #else
        Color(uiColor: .separator)
        #endif
    }

    public static var onAccent: Color {
        #if os(macOS)
        Color(nsColor: .alternateSelectedControlTextColor)
        #else
        Color.white
        #endif
    }

    public static var systemOrange: Color {
        #if os(macOS)
        Color(nsColor: .systemOrange)
        #else
        Color(uiColor: .systemOrange)
        #endif
    }

    public static var systemGreen: Color {
        #if os(macOS)
        Color(nsColor: .systemGreen)
        #else
        Color(uiColor: .systemGreen)
        #endif
    }

    public static var controlAccent: Color {
        #if os(macOS)
        Color(nsColor: .controlAccentColor)
        #else
        Color.accentColor
        #endif
    }
}
