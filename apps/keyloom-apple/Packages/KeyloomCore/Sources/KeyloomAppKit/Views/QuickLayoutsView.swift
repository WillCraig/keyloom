import KeyloomFFI
import SwiftUI

/// Whole-layer quick transforms (QWERTY, Dvorak, Colemak, Alt/Gui, Function row,
/// Transparent) with a mandatory before/after diff preview before splicing.
public struct QuickLayoutsView: View {
    @Bindable var store: EditorStore

    public init(store: EditorStore) {
        self.store = store
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    Text("Quick layouts")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(KeyloomTheme.keyCapInk.opacity(0.7))

                    Button("QWERTY") {
                        store.previewLetters(.qwerty)
                    }
                    .buttonStyle(.bordered)
                    .accessibilityIdentifier(AccessibilityID.quickQwerty)

                    Button("Dvorak") {
                        store.previewLetters(.dvorak)
                    }
                    .buttonStyle(.bordered)
                    .accessibilityIdentifier(AccessibilityID.quickDvorak)

                    Button("Colemak") {
                        store.previewLetters(.colemak)
                    }
                    .buttonStyle(.bordered)
                    .accessibilityIdentifier(AccessibilityID.quickColemak)

                    Button("Alt/Gui") {
                        store.previewAltGui()
                    }
                    .buttonStyle(.bordered)
                    .accessibilityIdentifier(AccessibilityID.quickAltGui)

                    if store.functionRowAvailable {
                        Button("Function row") {
                            store.previewFunctionRow()
                        }
                        .buttonStyle(.bordered)
                        .accessibilityIdentifier(AccessibilityID.quickFn)
                    }

                    Button("Transparent") {
                        store.previewTransparent()
                    }
                    .buttonStyle(.bordered)
                    .accessibilityIdentifier(AccessibilityID.quickTrans)
                }
            }
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier(AccessibilityID.quickActions)

            if let preview = store.quickPreview {
                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 10) {
                        Button("Cancel") {
                            store.cancelPreview()
                        }
                        .buttonStyle(.bordered)
                        .accessibilityIdentifier(AccessibilityID.previewCancel)

                        Button("Apply") {
                            store.applyPreview()
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(KeyloomTheme.accent)
                        .foregroundStyle(KeyloomTheme.inkOnAccent)
                        .accessibilityIdentifier(AccessibilityID.previewApply)

                        Text("\(preview.changes.count) change(s), \(preview.unchanged.count) unchanged")
                            .font(.footnote)
                            .foregroundStyle(KeyloomTheme.keyCapInk.opacity(0.8))

                        Spacer(minLength: 0)
                    }

                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 3) {
                            ForEach(preview.changes, id: \.index) { edit in
                                Text(edit.label)
                                    .font(.system(.caption, design: .monospaced))
                                    .foregroundStyle(KeyloomTheme.accent)
                                    .accessibilityIdentifier(AccessibilityID.previewChange(Int(edit.index)))
                                    .accessibilityLabel(edit.label)
                            }
                            ForEach(preview.unchanged, id: \.index) { edit in
                                Text(edit.label)
                                    .font(.system(.caption, design: .monospaced))
                                    .foregroundStyle(KeyloomTheme.keyCapInk.opacity(0.6))
                                    .accessibilityIdentifier(AccessibilityID.previewKeep(Int(edit.index)))
                                    .accessibilityLabel(edit.label)
                            }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .frame(maxHeight: 120)
                }
                .padding(10)
                .background(
                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                        .fill(KeyloomTheme.boardSurface)
                )
                .accessibilityElement(children: .contain)
                .accessibilityIdentifier(AccessibilityID.quickPreview)
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 8)
        .background(KeyloomTheme.chromeSurface)
    }
}
