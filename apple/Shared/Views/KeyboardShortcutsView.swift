import SwiftUI

/// Clean `⌘/` keyboard shortcuts cheat sheet accessible from the Help menu and `⌘/`.
public struct KeyboardShortcutsView: View {
    let store: TonusStore
    @Environment(\.dismiss) private var dismiss

    public init(store: TonusStore) {
        self.store = store
    }

    private var entries: [(keys: String, description: String)] {
        [
            ("Space", store.t("shortcuts", "space", fallback: "Play / Stop (Tempo, Practice, or Chord)")),
            ("T", store.t("shortcuts", "tapTempo", fallback: "Tap Tempo (in Tempo tab)")),
            ("⌘L", store.t("shortcuts", "toggleMic", fallback: "Listen / Stop Microphone")),
            ("⌘1–4", store.t("shortcuts", "switchTabs", fallback: "Switch Tabs (Tuner, Tempo, Chords, Practice)")),
            ("⌘,", store.t("shortcuts", "openSettings", fallback: "Open Settings")),
            ("Esc", store.t("shortcuts", "escape", fallback: "Stop ringing strings or close sheet / search")),
            ("⌘/", store.t("shortcuts", "showShortcuts", fallback: "Show Keyboard Shortcuts")),
        ]
    }

    public var body: some View {
        #if os(macOS)
        macSheetBody
        #else
        iosSheetBody
        #endif
    }

    #if os(macOS)
    private var macSheetBody: some View {
        VStack(alignment: .leading, spacing: TonusMetrics.spaceMD) {
            HStack(alignment: .center, spacing: TonusMetrics.spaceMD) {
                Text(store.t("shortcuts", "sheetTitle", fallback: "Keyboard Shortcuts"))
                    .font(.title3.weight(.semibold))
                    .foregroundStyle(.primary)
                Spacer(minLength: TonusMetrics.spaceSM)
                Button(store.t("shortcuts", "done", fallback: "Done")) {
                    dismiss()
                }
                .tonusGlassButtonStyle(prominent: true)
                .keyboardShortcut(.cancelAction)
                .controlSize(.small)
            }

            VStack(spacing: TonusMetrics.spaceXXS) {
                ForEach(Array(entries.enumerated()), id: \.element.keys) { _, entry in
                    shortcutRow(entry)
                }
            }
            .background(
                RoundedRectangle(cornerRadius: TonusMetrics.radiusLG, style: .continuous)
                    .fill(store.palette.cardSurface.opacity(store.palette.cardOpacity))
            )
            .overlay(
                RoundedRectangle(cornerRadius: TonusMetrics.radiusLG, style: .continuous)
                    .strokeBorder(store.palette.borderSubtle, lineWidth: TonusMetrics.hairline)
            )
        }
        .padding(TonusMetrics.spaceLG)
        .frame(
            minWidth: TonusMetrics.shortcutsSheetWidth,
            idealWidth: TonusMetrics.shortcutsSheetWidth,
            minHeight: TonusMetrics.shortcutsSheetMinHeight,
            idealHeight: TonusMetrics.shortcutsSheetIdealHeight
        )
        .background(store.palette.surfaceTint)
        .tint(store.uiTint)
        .preferredColorScheme(store.effectivePreferredColorScheme)
    }
    #endif

    private var iosSheetBody: some View {
        NavigationStack {
            List {
                Section {
                    ForEach(entries, id: \.keys) { entry in
                        shortcutRow(entry)
                            .listRowBackground(store.palette.cardSurface.opacity(store.palette.cardOpacity))
                    }
                }
            }
            .scrollContentBackground(.hidden)
            .background(store.palette.surfaceTint)
            .navigationTitle(store.t("shortcuts", "sheetTitle", fallback: "Keyboard Shortcuts"))
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button(store.t("shortcuts", "done", fallback: "Done")) {
                        dismiss()
                    }
                    .keyboardShortcut(.cancelAction)
                }
            }
        }
        .tint(store.uiTint)
        .preferredColorScheme(store.effectivePreferredColorScheme)
    }

    private func shortcutRow(_ entry: (keys: String, description: String)) -> some View {
        HStack(spacing: TonusMetrics.spaceMD) {
            Text(entry.description)
                .font(.body)
                .foregroundStyle(.primary)
            Spacer(minLength: TonusMetrics.spaceSM)
            Text(verbatim: entry.keys)
                .font(.callout.weight(.semibold).monospaced())
                .foregroundStyle(.primary)
                .padding(.horizontal, TonusMetrics.spaceSM)
                .frame(minWidth: TonusMetrics.keycapBadgeMinWidth, minHeight: TonusMetrics.keycapBadgeHeight)
                .background(
                    RoundedRectangle(cornerRadius: TonusMetrics.radiusXS, style: .continuous)
                        .fill(store.palette.wellTop)
                )
                .overlay(
                    RoundedRectangle(cornerRadius: TonusMetrics.radiusXS, style: .continuous)
                        .strokeBorder(store.palette.borderStrong, lineWidth: TonusMetrics.hairline)
                )
        }
        .padding(.horizontal, TonusMetrics.spaceMD)
        .padding(.vertical, TonusMetrics.spaceSM)
    }
}
