import SwiftUI

/// Liquid Glass wrapper honoring `#available(iOS 26, macOS 26, *)` and `accessibilityReduceTransparency`.
public struct TonusAdaptiveGlass<S: InsettableShape>: ViewModifier {
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
    let shape: S
    let interactive: Bool

    @ViewBuilder
    public func body(content: Content) -> some View {
        if reduceTransparency {
            content
                .background(.regularMaterial, in: shape)
                .overlay(shape.strokeBorder(TonusSemanticColor.separator, lineWidth: TonusMetrics.hairline))
        } else if #available(iOS 26, macOS 26, *) {
            if interactive {
                content.glassEffect(.regular.interactive(), in: shape)
            } else {
                content.glassEffect(.regular, in: shape)
            }
        } else {
            content
                .background(.ultraThinMaterial, in: shape)
                .overlay(
                    shape.strokeBorder(
                        TonusSemanticColor.separator.opacity(TonusMetrics.opacityMedium),
                        lineWidth: TonusMetrics.hairline
                    )
                )
        }
    }
}

public extension View {
    func tonusGlass<S: InsettableShape>(in shape: S, interactive: Bool = false) -> some View {
        modifier(TonusAdaptiveGlass(shape: shape, interactive: interactive))
    }

    @ViewBuilder
    func tonusGlassButtonStyle(prominent: Bool = false) -> some View {
        if #available(iOS 26, macOS 26, *) {
            if prominent {
                self.buttonStyle(.glassProminent)
            } else {
                self.buttonStyle(.glass)
                    .tint(nil)
            }
        } else {
            if prominent {
                self.buttonStyle(.borderedProminent)
            } else {
                self.buttonStyle(.bordered)
                    .tint(nil)
            }
        }
    }

    func tonusSolidProminentButtonStyle(
        fill: Color,
        foreground: Color,
        compact: Bool = false,
        fullWidth: Bool = false
    ) -> some View {
        self.buttonStyle(
            TonusSolidProminentButtonStyle(
                fill: fill,
                foreground: foreground,
                compact: compact,
                fullWidth: fullWidth
            )
        )
    }

    /// Preserves native `.toggleStyle(.switch)` when focused (and on iOS), while keeping
    /// the ON track vibrantly tinted and legible on unfocused macOS windows (`controlActiveState == .inactive`).
    func tonusSwitchToggle(
        tint: Color?,
        expands: Bool = true,
        compact: Bool = false
    ) -> some View {
        modifier(TonusSwitchToggleModifier(tint: tint, expands: expands, compact: compact))
    }

    /// Dynamic leading/trailing scroll fade driven by live `onScrollGeometryChange`.
    /// Adds zero fade when content fits completely or reaches the corresponding edge.
    func tonusHorizontalScrollFade(fadeWidth: CGFloat = TonusMetrics.scrollFadeWidth) -> some View {
        modifier(TonusHorizontalScrollFadeModifier(fadeWidth: fadeWidth))
    }

    /// Applies soft OS 26 Liquid Glass scroll edge layering beneath floating toolbars/sidebars/tab bars.
    @ViewBuilder
    func tonusScrollEdgeEffect() -> some View {
        if #available(iOS 26.0, macOS 26.0, *) {
            self.scrollEdgeEffectStyle(.soft, for: .all)
        } else {
            self
        }
    }
}

/// Preserves legible tinted switch tracks when macOS windows lose focus (`controlActiveState == .inactive`).
private struct TonusSwitchToggleModifier: ViewModifier {
    #if os(macOS)
    @Environment(\.controlActiveState) private var controlActiveState
    #endif
    let tint: Color?
    let expands: Bool
    let compact: Bool

    @ViewBuilder
    func body(content: Content) -> some View {
        #if os(macOS)
        if controlActiveState == .inactive {
            content
                .toggleStyle(
                    TonusInactiveSwitchToggleStyle(
                        tint: tint ?? TonusSemanticColor.controlAccent,
                        expands: expands,
                        compact: compact
                    )
                )
        } else {
            content
                .toggleStyle(.switch)
                .tint(tint)
        }
        #else
        content
            .toggleStyle(.switch)
            .tint(tint)
        #endif
    }
}

#if os(macOS)
private struct TonusInactiveSwitchToggleStyle: ToggleStyle {
    @Environment(\.isEnabled) private var isEnabled
    @Environment(\.labelsVisibility) private var labelsVisibility
    let tint: Color
    let expands: Bool
    let compact: Bool

    func makeBody(configuration: Configuration) -> some View {
        let trackW = compact ? TonusMetrics.toggleSwitchWidthSmall : TonusMetrics.toggleSwitchWidth
        let trackH = compact ? TonusMetrics.toggleSwitchHeightSmall : TonusMetrics.toggleSwitchHeight
        let knobD = trackH - TonusMetrics.toggleKnobInset * 2
        let travel = (trackW - knobD - TonusMetrics.toggleKnobInset * 2) * 0.5
        let isOn = configuration.isOn
        let trackFill: Color = isOn
            ? tint.opacity(isEnabled ? TonusMetrics.toggleInactiveFillOpacity : TonusMetrics.opacityMedium)
            : Color.primary.opacity(isEnabled ? TonusMetrics.opacitySoft : TonusMetrics.opacitySubtle)
        let strokeColor: Color = isOn
            ? tint.opacity(isEnabled ? 1.0 : TonusMetrics.opacityMedium)
            : TonusSemanticColor.separator.opacity(TonusMetrics.opacityStrong)

        let switchControl = Button {
            configuration.isOn.toggle()
        } label: {
            ZStack {
                Capsule(style: .continuous)
                    .fill(trackFill)
                    .overlay(
                        Capsule(style: .continuous)
                            .strokeBorder(strokeColor, lineWidth: TonusMetrics.hairline)
                    )
                Circle()
                    .fill(Color.white.opacity(isEnabled ? 1.0 : TonusMetrics.opacityStrong))
                    .frame(width: knobD, height: knobD)
                    .shadow(
                        color: .black.opacity(TonusMetrics.opacitySubtle * 2),
                        radius: TonusMetrics.toggleKnobShadowRadius,
                        x: TonusMetrics.spaceZero,
                        y: TonusMetrics.toggleKnobShadowY
                    )
                    .offset(x: isOn ? travel : -travel)
            }
            .frame(width: trackW, height: trackH)
            .contentShape(Capsule(style: .continuous))
        }
        .buttonStyle(.plain)
        .disabled(!isEnabled)
        .accessibilityAddTraits(.isButton)

        if labelsVisibility == .hidden {
            switchControl
        } else if expands {
            HStack(spacing: TonusMetrics.spaceSM) {
                configuration.label
                    .foregroundStyle(isEnabled ? .primary : .secondary)
                Spacer(minLength: TonusMetrics.spaceSM)
                switchControl
            }
        } else {
            HStack(spacing: TonusMetrics.spaceSM) {
                configuration.label
                    .foregroundStyle(isEnabled ? .primary : .secondary)
                switchControl
            }
        }
    }
}
#endif

private struct HorizontalScrollOverflow: Equatable, Sendable {
    var leading: Bool = false
    var trailing: Bool = false
}

private struct TonusHorizontalScrollFadeModifier: ViewModifier {
    let fadeWidth: CGFloat
    @State private var overflow = HorizontalScrollOverflow()

    func body(content: Content) -> some View {
        content
            .onScrollGeometryChange(for: HorizontalScrollOverflow.self) { geo in
                let maxOffset = max(TonusMetrics.spaceZero, geo.contentSize.width - geo.containerSize.width)
                let eps = TonusMetrics.scrollOverflowEpsilon
                let x = geo.contentOffset.x
                return HorizontalScrollOverflow(
                    leading: maxOffset > eps && x > eps,
                    trailing: maxOffset > eps && x < maxOffset - eps
                )
            } action: { _, next in
                overflow = next
            }
            .mask {
                HStack(spacing: TonusMetrics.spaceZero) {
                    if overflow.leading {
                        LinearGradient(
                            colors: [.clear, .black],
                            startPoint: .leading,
                            endPoint: .trailing
                        )
                        .frame(width: fadeWidth)
                    }
                    Color.black
                    if overflow.trailing {
                        LinearGradient(
                            colors: [.black, .clear],
                            startPoint: .leading,
                            endPoint: .trailing
                        )
                        .frame(width: fadeWidth)
                    }
                }
            }
    }
}

/// Adaptive wrapping layout for chip strips, voicing selectors, legends, and quick presets.
/// Eliminates horizontal peek/clipping across iPhone portrait, Landscape, `zh`/`ja`, and AX XL.
public struct TonusFlowLayout: Layout {
    public let spacing: CGFloat
    public let lineSpacing: CGFloat
    public let alignment: HorizontalAlignment

    public init(
        spacing: CGFloat = TonusMetrics.spaceXS,
        lineSpacing: CGFloat = TonusMetrics.spaceXS,
        alignment: HorizontalAlignment = .leading
    ) {
        self.spacing = spacing
        self.lineSpacing = lineSpacing
        self.alignment = alignment
    }

    public struct ComputedRow: Equatable, Sendable {
        public var indices: [Int] = []
        public var sizes: [CGSize] = []
        public var width: CGFloat = 0
        public var height: CGFloat = 0
    }

    /// Pure row-packing math shared by `TonusFlowLayout` and regression unit tests.
    /// Preserves actual oversized child widths (never clamps below what a child reported).
    public static func layoutRows(
        itemSizes: [CGSize],
        wrappedSizes: ((Int, CGFloat) -> CGSize)? = nil,
        maxWidth: CGFloat,
        spacing: CGFloat = TonusMetrics.spaceXS
    ) -> [ComputedRow] {
        var rows: [ComputedRow] = []
        var current = ComputedRow()
        let isMinWidthProbe = maxWidth.isFinite && maxWidth <= TonusMetrics.spaceZero
        let limit = (!isMinWidthProbe && maxWidth.isFinite && maxWidth > TonusMetrics.spaceZero) ? maxWidth : .infinity

        for (idx, measured) in itemSizes.enumerated() {
            if isMinWidthProbe {
                // Report one item per row so SwiftUI computes true wrappable minimum width.
                rows.append(ComputedRow(indices: [idx], sizes: [measured], width: measured.width, height: measured.height))
                continue
            }
            let size: CGSize
            if measured.width > limit, let wrappedSizes {
                let wrapped = wrappedSizes(idx, limit)
                // Keep the child's actual returned width so overflowing fixed-width children are reported honestly.
                size = CGSize(width: wrapped.width, height: max(measured.height, wrapped.height))
            } else {
                size = measured
            }
            let candidateW = current.indices.isEmpty ? size.width : (current.width + spacing + size.width)
            if !current.indices.isEmpty && candidateW > limit {
                rows.append(current)
                current = ComputedRow(indices: [idx], sizes: [size], width: size.width, height: size.height)
            } else {
                current.indices.append(idx)
                current.sizes.append(size)
                current.width = candidateW
                current.height = max(current.height, size.height)
            }
        }
        if !current.indices.isEmpty {
            rows.append(current)
        }
        return rows
    }

    private func buildRows(maxWidth: CGFloat, subviews: Subviews) -> [ComputedRow] {
        let measured = subviews.map { $0.sizeThatFits(.unspecified) }
        return Self.layoutRows(
            itemSizes: measured,
            wrappedSizes: { idx, limit in
                subviews[idx].sizeThatFits(ProposedViewSize(width: limit, height: nil))
            },
            maxWidth: maxWidth,
            spacing: spacing
        )
    }

    public func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let rows = buildRows(maxWidth: proposal.width ?? .infinity, subviews: subviews)
        let totalW = rows.map(\.width).max() ?? TonusMetrics.spaceZero
        let totalH = rows.reduce(TonusMetrics.spaceZero) { $0 + $1.height }
            + CGFloat(max(0, rows.count - 1)) * lineSpacing
        let finalW = (proposal.width ?? totalW).isFinite ? max(proposal.width ?? totalW, totalW) : totalW
        return CGSize(width: finalW, height: totalH)
    }

    public func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let rows = buildRows(maxWidth: bounds.width, subviews: subviews)
        var y = bounds.minY
        for row in rows {
            let extra = max(TonusMetrics.spaceZero, bounds.width - row.width)
            var x: CGFloat = switch alignment {
            case .center: bounds.minX + extra * 0.5
            case .trailing: bounds.minX + extra
            default: bounds.minX
            }
            for (itemIdx, subIdx) in row.indices.enumerated() {
                let sz = row.sizes[itemIdx]
                let itemY = y + (row.height - sz.height) * 0.5
                subviews[subIdx].place(
                    at: CGPoint(x: x, y: itemY),
                    anchor: .topLeading,
                    proposal: ProposedViewSize(width: sz.width, height: sz.height)
                )
                x += sz.width + spacing
            }
            y += row.height + lineSpacing
        }
    }
}

/// Solid capsule CTA that keeps >= 4.5:1 contrast in both active and inactive macOS windows.
/// System `.glassProminent` / `.borderedProminent` dim their fill when `controlActiveState == .inactive`
/// while forced foreground ink stays fixed, washing out Stop/Start/Play labels.
public struct TonusSolidProminentButtonStyle: ButtonStyle {
    @Environment(\.isEnabled) private var isEnabled
    let fill: Color
    let foreground: Color
    let compact: Bool
    let fullWidth: Bool

    public init(fill: Color, foreground: Color, compact: Bool = false, fullWidth: Bool = false) {
        self.fill = fill
        self.foreground = foreground
        self.compact = compact
        self.fullWidth = fullWidth
    }

    public func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .fontWeight(.semibold)
            .foregroundStyle(foreground)
            .padding(.horizontal, compact ? TonusMetrics.spaceSM : TonusMetrics.spaceMD)
            .padding(.vertical, compact ? TonusMetrics.spaceXS : TonusMetrics.spaceSM)
            .frame(maxWidth: fullWidth ? .infinity : nil)
            .background(
                Capsule(style: .continuous)
                    .fill(fill.opacity(isEnabled ? (configuration.isPressed ? TonusMetrics.opacityStrong : 1.0) : TonusMetrics.opacityMedium))
            )
            .overlay(
                Capsule(style: .continuous)
                    .strokeBorder(foreground.opacity(TonusMetrics.opacitySubtle), lineWidth: TonusMetrics.hairline)
            )
            .contentShape(Capsule(style: .continuous))
            .scaleEffect(configuration.isPressed ? 0.98 : 1.0)
            .animation(.easeOut(duration: 0.12), value: configuration.isPressed)
    }
}

/// Shared studio card surface (never nests `.glassEffect` inside `.glassEffect`).
public struct TonusCard<Content: View>: View {
    let palette: TonusPalette
    let content: Content

    public init(palette: TonusPalette, @ViewBuilder content: () -> Content) {
        self.palette = palette
        self.content = content()
    }

    public var body: some View {
        content
            .background(
                RoundedRectangle(cornerRadius: TonusMetrics.radiusLG, style: .continuous)
                    .fill(palette.cardSurface.opacity(palette.cardOpacity))
            )
            .overlay(
                RoundedRectangle(cornerRadius: TonusMetrics.radiusLG, style: .continuous)
                    .strokeBorder(TonusSemanticColor.separator.opacity(palette.usesSystemAccent ? TonusMetrics.opacityStrong : TonusMetrics.opacityMedium), lineWidth: TonusMetrics.hairline)
            )
    }
}
