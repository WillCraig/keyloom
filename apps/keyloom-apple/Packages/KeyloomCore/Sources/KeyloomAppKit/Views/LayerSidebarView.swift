import KeyloomFFI
import SwiftUI

/// Layer switcher and layer-level editing controls (rename, fill reserved layer,
/// clear to `&trans` or `&none`).
public struct LayerSidebarView: View {
    @Bindable var store: EditorStore

    public init(store: EditorStore) {
        self.store = store
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(store.layers, id: \.index) { layer in
                        let idx = Int(layer.index)
                        let active = idx == store.activeLayerIndex
                        let title = layer.displayName ?? layer.name

                        Button {
                            store.selectLayer(idx)
                        } label: {
                            HStack(spacing: 6) {
                                Text(title)
                                    .font(.subheadline.weight(active ? .semibold : .regular))
                                if layer.isReserved {
                                    Text("Reserved")
                                        .font(.caption2)
                                        .padding(.horizontal, 5)
                                        .padding(.vertical, 2)
                                        .background(Capsule().fill(Color.secondary.opacity(0.25)))
                                }
                            }
                            .padding(.horizontal, 10)
                            .padding(.vertical, 6)
                            .background(
                                RoundedRectangle(cornerRadius: 7, style: .continuous)
                                    .fill(active ? KeyloomTheme.accent : KeyloomTheme.keyCapDefault)
                            )
                            .foregroundStyle(active ? KeyloomTheme.inkOnAccent : KeyloomTheme.keyCapInk)
                        }
                        .buttonStyle(.plain)
                        .accessibilityIdentifier(AccessibilityID.layer(idx))
                        .accessibilityLabel(layer.isReserved ? "\(title), reserved" : title)
                        .accessibilityHint("Shows this layer's bindings on the keyboard.")
                        .accessibilityAddTraits(active ? .isSelected : [])
                    }
                }
            }

            HStack(spacing: 10) {
                TextField("Layer name", text: $store.layerNameFieldText)
                    .textFieldStyle(.roundedBorder)
                    .frame(maxWidth: 180)
                    .onSubmit {
                        store.renameCurrentLayer()
                    }
                    .accessibilityIdentifier(AccessibilityID.layerName)
                    .accessibilityLabel("Layer name")

                Button("Rename") {
                    store.renameCurrentLayer()
                }
                .buttonStyle(.bordered)
                .accessibilityIdentifier(AccessibilityID.layerRename)

                if store.activeLayer?.isEmpty == true {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8) {
                            ForEach(store.layers, id: \.index) { source in
                                let sourceIdx = Int(source.index)
                                if sourceIdx != store.activeLayerIndex && !source.isEmpty {
                                    let sourceName = source.displayName ?? source.name
                                    Button("Fill from \(sourceName)") {
                                        store.fillCurrentLayer(from: sourceIdx)
                                    }
                                    .buttonStyle(.bordered)
                                    .accessibilityIdentifier(AccessibilityID.fillFrom(sourceIdx))
                                }
                            }
                        }
                    }
                } else {
                    Button("Clear to transparent") {
                        store.clearCurrentLayer(.trans)
                    }
                    .buttonStyle(.bordered)
                    .accessibilityIdentifier(AccessibilityID.clearTrans)

                    Button("Clear to none") {
                        store.clearCurrentLayer(.none)
                    }
                    .buttonStyle(.bordered)
                    .accessibilityIdentifier(AccessibilityID.clearNone)
                }

                Spacer(minLength: 0)
            }
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier(AccessibilityID.layerActions)
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
        .background(KeyloomTheme.chromeSurface)
    }
}
