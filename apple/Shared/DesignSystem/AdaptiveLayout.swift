import SwiftUI

/// Thin SwiftUI adapter over Spina-generated `SpinaAdaptive` contracts.
/// Drives every layout choice strictly from container geometry and posture — zero device-model checks.
public struct TonusAdaptiveLayout: Sendable, Equatable {
    public let spina: SpinaAdaptiveLayout

    public init(spina: SpinaAdaptiveLayout) {
        self.spina = spina
    }

    public static let standard = TonusAdaptiveLayout(
        spina: SpinaAdaptive.classify(widthPt: TonusMetrics.windowIdealWidth, heightPt: TonusMetrics.windowIdealHeight, posture: .flat)
    )

    public static func from(size: CGSize, posture: SpinaPosture = .flat) -> TonusAdaptiveLayout {
        TonusAdaptiveLayout(spina: SpinaAdaptive.classify(widthPt: size.width, heightPt: size.height, posture: posture))
    }

    public var sizeClass: SpinaSizeClass { spina.sizeClass }
    public var effectivePaneCount: Int { spina.effectivePaneCount }
    public var gutterPt: CGFloat { spina.gutterPt }
    public var minTouchTargetPt: CGFloat { spina.minTouchTargetPt }
    public var navPattern: SpinaNavPattern { spina.navPattern }
    public var isCompactHeight: Bool { spina.isCompactHeight }
    public var trailingTopBarClearancePt: CGFloat { spina.trailingTopBarClearancePt }

    /// Unfolded compact-height landscape (e.g., dual-pane horizontal fold) uses a top horizontal
    /// toolbar with `SpinaAdaptive`'s `88pt` trailing clearance instead of a vertical rail.
    public var isCompactHeightLandscapeDuo: Bool {
        spina.isCompactHeight && spina.sizeClass >= .mediumFold
    }

    public var useSplitView: Bool {
        spina.effectivePaneCount >= 2 && !isCompactHeightLandscapeDuo
    }
}

private struct TonusAdaptiveLayoutKey: EnvironmentKey {
    static let defaultValue: TonusAdaptiveLayout = .standard
}

public extension EnvironmentValues {
    var tonusAdaptive: TonusAdaptiveLayout {
        get { self[TonusAdaptiveLayoutKey.self] }
        set { self[TonusAdaptiveLayoutKey.self] = newValue }
    }
}

public extension View {
    func tonusMinTouchTarget(_ adaptive: TonusAdaptiveLayout) -> some View {
        frame(minWidth: adaptive.minTouchTargetPt, minHeight: adaptive.minTouchTargetPt)
    }
}
