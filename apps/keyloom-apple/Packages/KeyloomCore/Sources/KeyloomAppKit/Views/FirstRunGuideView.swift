import SwiftUI

public struct FirstRunGuideView: View {
    @Bindable var store: EditorStore

    public init(store: EditorStore) {
        self.store = store
    }

    public var body: some View {
        if store.showGuide {
            HStack(alignment: .top, spacing: 16) {
                VStack(alignment: .leading, spacing: 4) {
                    ForEach(Array(EditorStore.guideSteps.enumerated()), id: \.offset) { index, step in
                        Text("\(index + 1). \(step)")
                            .font(.callout)
                            .foregroundStyle(KeyloomTheme.keyCapInk)
                            .accessibilityIdentifier(AccessibilityID.guideStep(index + 1))
                            .accessibilityLabel(step)
                    }
                }
                Spacer(minLength: 8)
                Button("Dismiss") {
                    store.dismissGuide()
                }
                .buttonStyle(.bordered)
                .accessibilityIdentifier(AccessibilityID.guideDismiss)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 10)
            .background(KeyloomTheme.chromeSurface)
            .overlay(alignment: .bottom) {
                Divider().overlay(KeyloomTheme.keyCapBorder)
            }
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier(AccessibilityID.guide)
        }
    }
}
