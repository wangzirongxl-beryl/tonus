import SwiftUI
import TonusCore

/// Shared labeled Practice mix bar exposing Metronome mode (`Off | Beat | Full`),
/// click-voice selector, independent Metronome volume slider + mute toggle,
/// and (optionally) String Timbre (`Steel | Nylon`) + Guitar volume slider.
public struct PracticeMixBar: View {
    let store: TonusStore
    var showGuitarControls: Bool = true
    @Environment(\.dynamicTypeSize) private var dynamicTypeSize

    public init(store: TonusStore, showGuitarControls: Bool = true) {
        self.store = store
        self.showGuitarControls = showGuitarControls
    }

    private func voiceTitle(_ voice: TonusMetroVoice) -> String {
        switch voice {
        case .wood: store.t("metronome", "soundWood", fallback: "Wood")
        case .digital: store.t("metronome", "soundDigital", fallback: "Digital")
        case .rim: store.t("metronome", "soundRim", fallback: "Rim")
        }
    }

    public var body: some View {
        ViewThatFits(in: .horizontal) {
            // Wide: both clusters cleanly single-line side-by-side
            HStack(spacing: TonusMetrics.spaceLG) {
                metronomeClusterInline
                if showGuitarControls {
                    Rectangle()
                        .fill(store.palette.borderSubtle)
                        .frame(width: TonusMetrics.hairline, height: TonusMetrics.spaceXL)
                    guitarClusterInline
                }
                Spacer(minLength: TonusMetrics.spaceZero)
            }
            // Medium (e.g. macOS card / iPad): both clusters symmetrically single-line stacked
            VStack(alignment: .leading, spacing: TonusMetrics.spaceSM) {
                metronomeClusterInline
                if showGuitarControls {
                    guitarClusterInline
                }
            }
            // Compact (iPhone / AX XL): both clusters symmetrically two-line stacked
            VStack(alignment: .leading, spacing: TonusMetrics.spaceSM) {
                metronomeClusterStacked
                if showGuitarControls {
                    guitarClusterStacked
                }
            }
        }
    }

    private var metronomeControls: some View {
        let mixBinding = Binding(
            get: { store.trainerClickMix },
            set: { v in
                store.trainerClickMix = v
                if store.trainerPlaying { store.pushTrainerConfig() }
            }
        )
        return HStack(spacing: TonusMetrics.spaceSM) {
            Label(store.t("practice", "clickMix", fallback: "Click"), systemImage: "metronome")
                .font(.caption.weight(.semibold))
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: true, vertical: false)

            Picker(store.t("practice", "clickMix", fallback: "Click"), selection: mixBinding) {
                Text(store.t("practice", "clickOff", fallback: "Off")).tag(0)
                Text(store.t("practice", "clickBeat", fallback: "Beat")).tag(1)
                Text(store.t("practice", "clickFull", fallback: "Full")).tag(2)
            }
            .pickerStyle(.segmented)
            .labelsHidden()
            .fixedSize(horizontal: true, vertical: false)

            metronomeVoiceMenu
        }
    }

    private var metronomeControlsWrappable: some View {
        let mixBinding = Binding(
            get: { store.trainerClickMix },
            set: { v in
                store.trainerClickMix = v
                if store.trainerPlaying { store.pushTrainerConfig() }
            }
        )
        return TonusFlowLayout(spacing: TonusMetrics.spaceSM, lineSpacing: TonusMetrics.spaceXS, alignment: .leading) {
            Label(store.t("practice", "clickMix", fallback: "Click"), systemImage: "metronome")
                .font(.caption.weight(.semibold))
                .foregroundStyle(.secondary)

            if dynamicTypeSize.isAccessibilitySize {
                Picker(store.t("practice", "clickMix", fallback: "Click"), selection: mixBinding) {
                    Text(store.t("practice", "clickOff", fallback: "Off")).tag(0)
                    Text(store.t("practice", "clickBeat", fallback: "Beat")).tag(1)
                    Text(store.t("practice", "clickFull", fallback: "Full")).tag(2)
                }
                .pickerStyle(.menu)
            } else {
                Picker(store.t("practice", "clickMix", fallback: "Click"), selection: mixBinding) {
                    Text(store.t("practice", "clickOff", fallback: "Off")).tag(0)
                    Text(store.t("practice", "clickBeat", fallback: "Beat")).tag(1)
                    Text(store.t("practice", "clickFull", fallback: "Full")).tag(2)
                }
                .pickerStyle(.segmented)
                .labelsHidden()
            }

            metronomeVoiceMenu
        }
    }

    private var metronomeVoiceMenu: some View {
        Menu {
            ForEach(TonusMetroVoice.allCases) { v in
                Button {
                    store.metroVoice = v
                    store.syncEngine()
                } label: {
                    if store.metroVoice == v {
                        Label(voiceTitle(v), systemImage: "checkmark")
                    } else {
                        Text(voiceTitle(v))
                    }
                }
            }
        } label: {
            Text(voiceTitle(store.metroVoice))
                .font(.caption.weight(.medium))
                .lineLimit(1)
        }
        #if os(macOS)
        .menuStyle(.borderlessButton)
        #else
        .menuStyle(.automatic)
        #endif
        .fixedSize(horizontal: true, vertical: false)
        .help(store.t("practice", "clickVoice", fallback: "Voice"))
        .accessibilityLabel(store.t("practice", "clickVoice", fallback: "Voice"))
    }

    private var metronomeVolume: some View {
        volumeControl(
            label: store.t("practice", "metroVolume", fallback: "Click Vol"),
            help: store.t("practice", "muteClickHelp", fallback: "Mute or restore metronome click"),
            value: Binding(
                get: { store.metroVolume },
                set: { store.setMetroVolume($0, persist: false) }
            ),
            isMuted: store.trainerClickMix == 0 || store.metroVolume <= 0.01,
            onToggleMute: { store.toggleMetroMute() },
            onCommit: { store.saveState() }
        )
        .disabled(store.trainerClickMix == 0)
        .opacity(store.trainerClickMix == 0 ? TonusMetrics.opacityMedium : 1)
    }

    private var metronomeClusterInline: some View {
        HStack(spacing: TonusMetrics.spaceSM) {
            metronomeControls
            metronomeVolume
        }
        .fixedSize(horizontal: true, vertical: false)
    }

    private var metronomeClusterStacked: some View {
        VStack(alignment: .leading, spacing: TonusMetrics.spaceXS) {
            metronomeControlsWrappable
            metronomeVolume
        }
    }

    private var guitarControlsWrappable: some View {
        let matBinding = Binding(
            get: { store.stringMaterial },
            set: { mat in
                store.stringMaterial = mat
                store.syncEngine()
                if store.trainerPlaying { store.pushTrainerConfig() }
            }
        )
        return TonusFlowLayout(spacing: TonusMetrics.spaceSM, lineSpacing: TonusMetrics.spaceXS, alignment: .leading) {
            Label(store.t("practice", "materialLabel", fallback: "Strings"), systemImage: "guitars")
                .font(.caption.weight(.semibold))
                .foregroundStyle(.secondary)

            if dynamicTypeSize.isAccessibilitySize {
                Picker(store.t("practice", "materialLabel", fallback: "Strings"), selection: matBinding) {
                    Text(store.t("settings", "stringSteel", fallback: "Steel")).tag(TonusMaterialKind.steel)
                    Text(store.t("settings", "stringNylon", fallback: "Nylon")).tag(TonusMaterialKind.nylon)
                }
                .pickerStyle(.menu)
            } else {
                Picker(store.t("practice", "materialLabel", fallback: "Strings"), selection: matBinding) {
                    Text(store.t("settings", "stringSteel", fallback: "Steel")).tag(TonusMaterialKind.steel)
                    Text(store.t("settings", "stringNylon", fallback: "Nylon")).tag(TonusMaterialKind.nylon)
                }
                .pickerStyle(.segmented)
                .labelsHidden()
            }
        }
    }

    private var guitarControls: some View {
        HStack(spacing: TonusMetrics.spaceSM) {
            Label(store.t("practice", "materialLabel", fallback: "Strings"), systemImage: "guitars")
                .font(.caption.weight(.semibold))
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: true, vertical: false)

            Picker(store.t("practice", "materialLabel", fallback: "Strings"), selection: Binding(
                get: { store.stringMaterial },
                set: { mat in
                    store.stringMaterial = mat
                    store.syncEngine()
                    if store.trainerPlaying { store.pushTrainerConfig() }
                }
            )) {
                Text(store.t("settings", "stringSteel", fallback: "Steel")).tag(TonusMaterialKind.steel)
                Text(store.t("settings", "stringNylon", fallback: "Nylon")).tag(TonusMaterialKind.nylon)
            }
            .pickerStyle(.segmented)
            .labelsHidden()
            .fixedSize(horizontal: true, vertical: false)
        }
    }

    private var guitarVolume: some View {
        volumeControl(
            label: store.t("practice", "guitarVolume", fallback: "Guitar Vol"),
            help: store.t("practice", "muteGuitarHelp", fallback: "Mute or restore guitar audio"),
            value: Binding(
                get: { store.practiceGuitarVolume },
                set: { store.setPracticeGuitarVolume($0, persist: false) }
            ),
            isMuted: store.practiceGuitarVolume <= 0.01,
            onToggleMute: { store.toggleGuitarMute() },
            onCommit: { store.saveState() }
        )
    }

    private var guitarClusterInline: some View {
        HStack(spacing: TonusMetrics.spaceSM) {
            guitarControls
            guitarVolume
        }
        .fixedSize(horizontal: true, vertical: false)
    }

    private var guitarClusterStacked: some View {
        VStack(alignment: .leading, spacing: TonusMetrics.spaceXS) {
            guitarControlsWrappable
            guitarVolume
        }
    }

    private func volumeControl(
        label: String,
        help: String,
        value: Binding<Double>,
        isMuted: Bool,
        onToggleMute: @escaping () -> Void,
        onCommit: @escaping () -> Void
    ) -> some View {
        let pct = Int((value.wrappedValue * 100.0).rounded())
        return HStack(spacing: TonusMetrics.spaceXS) {
            Button(action: onToggleMute) {
                Image(systemName: isMuted ? "speaker.slash.fill" : (pct < 50 ? "speaker.wave.1.fill" : "speaker.wave.2.fill"))
                    .font(.caption)
                    .foregroundStyle(isMuted ? .secondary : store.palette.accentBright)
                    .frame(width: TonusMetrics.mixIconBtnSize, height: TonusMetrics.mixIconBtnSize)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .help(help)
            .accessibilityLabel(label)

            Slider(value: value, in: 0...1, onEditingChanged: { editing in
                if !editing { onCommit() }
            })
            .controlSize(.small)
            .tint(store.uiTint)
            .frame(minWidth: TonusMetrics.mixSliderMinWidth, idealWidth: TonusMetrics.mixSliderIdealWidth, maxWidth: TonusMetrics.mixSliderIdealWidth)
            .accessibilityLabel(label)

            Text(verbatim: "\(pct)%")
                .font(.caption2.weight(.medium).monospacedDigit())
                .foregroundStyle(.secondary)
                .frame(minWidth: TonusMetrics.mixPctMinWidth, alignment: .trailing)
        }
    }
}
