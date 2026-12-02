import Accessibility
import KeyloomFFI
import SwiftUI

/// Bottom / side inspector for plain-language action search, modifier combos,
/// and raw ZMK binding editing.
public struct KeyInspectorView: View {
    @Bindable var store: EditorStore
    @FocusState private var focusedField: InspectorField?

    private enum InspectorField: Hashable {
        case search
        case binding
    }

    public init(store: EditorStore) {
        self.store = store
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if let rejected = store.rejectedBindingMessage {
                rejectedBindingBanner(rejected)
            }

            // Plain-language action search
            HStack(spacing: 12) {
                Text("Find")
                    .font(.subheadline.weight(.medium))
                    .foregroundStyle(KeyloomTheme.keyCapInk)

                TextField("backspace, equals, layer", text: $store.searchQuery)
                    .textFieldStyle(.roundedBorder)
                    .frame(maxWidth: 280)
                    .focused($focusedField, equals: .search)
                    .onSubmit {
                        store.applyFirstSearchMatch()
                    }
                    .modifier(NoAutocapitalizationModifier())
                    .accessibilityIdentifier(AccessibilityID.findKey)
                    .accessibilityLabel("Search keys")

                Text(EditorStore.hintText)
                    .font(.footnote)
                    .foregroundStyle(KeyloomTheme.keyCapInk.opacity(0.75))
                    .accessibilityIdentifier(AccessibilityID.hint)
                    .accessibilityLabel(EditorStore.hintText)

                Spacer(minLength: 0)
            }

            // Ranked search picks
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(Array(store.searchMatches.enumerated()), id: \.offset) { index, pick in
                        Button(pick.title) {
                            store.applySearchMatch(at: index)
                        }
                        .buttonStyle(.bordered)
                        .help(pick.detail)
                        .accessibilityIdentifier(AccessibilityID.pick(index))
                        .accessibilityLabel(pick.title)
                        .accessibilityHint(pick.detail)
                    }
                }
            }

            // Modifier row + press style
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(store.modifiers, id: \.index) { modifier in
                        let isOn = store.selectedModifiers.contains(modifier.index)
                        let buttonLabel = isOn ? "\(modifier.label) on" : modifier.label

                        Button(buttonLabel) {
                            store.toggleModifier(modifier.index)
                        }
                        .buttonStyle(.bordered)
                        .tint(isOn ? KeyloomTheme.accent : nil)
                        .accessibilityIdentifier(AccessibilityID.modifier(modifier.keycode))
                        .accessibilityLabel(buttonLabel)
                    }

                    Divider().frame(height: 20)

                    Button("Tap") {
                        store.applyModifierStyle(.tap)
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(KeyloomTheme.accent)
                    .foregroundStyle(KeyloomTheme.inkOnAccent)
                    .accessibilityIdentifier(AccessibilityID.styleTap)

                    Button("Sticky") {
                        store.applyModifierStyle(.sticky)
                    }
                    .buttonStyle(.bordered)
                    .accessibilityIdentifier(AccessibilityID.styleSticky)

                    Button("Hold then tap") {
                        store.applyModifierStyle(.holdTap)
                    }
                    .buttonStyle(.bordered)
                    .accessibilityIdentifier(AccessibilityID.styleHold)
                }
            }
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier(AccessibilityID.modifierRow)

            // Raw ZMK binding field + plain-language description
            HStack(spacing: 12) {
                Text("Binding")
                    .font(.subheadline.weight(.medium))
                    .foregroundStyle(KeyloomTheme.keyCapInk)

                TextField("Binding", text: $store.bindingFieldText)
                    .textFieldStyle(.roundedBorder)
                    .font(.body.monospaced())
                    .frame(maxWidth: 340)
                    .focused($focusedField, equals: .binding)
                    .onSubmit {
                        _ = store.commitBindingField()
                    }
                    .modifier(NoAutocapitalizationModifier())
                    .accessibilityIdentifier(AccessibilityID.binding)
                    .accessibilityLabel("Binding")
                    .accessibilityHint("Raw ZMK behavior. Press Return to apply it to the selected key.")

                Button("Apply") {
                    _ = store.commitBindingField()
                }
                .buttonStyle(.bordered)
                .disabled(store.selectedKeyIndex == nil)
                .accessibilityIdentifier(AccessibilityID.bindingApply)
                .accessibilityLabel("Apply binding")
                .accessibilityHint("Writes the raw binding to the selected key, or explains why it was rejected.")

                if let action = store.currentBindingAction {
                    Text(action.title)
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(KeyloomTheme.accent)
                        .accessibilityIdentifier(AccessibilityID.bindingName)
                        .accessibilityLabel(action.title)

                    Text(action.detail)
                        .font(.footnote)
                        .foregroundStyle(KeyloomTheme.keyCapInk.opacity(0.8))
                        .lineLimit(2)
                        .accessibilityIdentifier(AccessibilityID.bindingDetail)
                        .accessibilityLabel(action.detail)
                }

                Spacer(minLength: 0)
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
        .background(KeyloomTheme.chromeSurface)
        .onChange(of: store.searchFocusToken) { _, _ in
            focusedField = .search
        }
        .onChange(of: store.rejectedBindingMessage) { _, message in
            // The banner is visible text; the announcement makes VoiceOver read
            // the rejection immediately instead of waiting for the status bar.
            guard let message else { return }
            AccessibilityNotification.Announcement(message).post()
        }
    }

    /// Banner for a rejected raw binding. The bytes on disk stay untouched, so
    /// the message names the key and says the file was not written.
    private func rejectedBindingBanner(_ message: String) -> some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: "exclamationmark.triangle.fill")
                .foregroundStyle(.orange)
                .accessibilityHidden(true)

            Text(message)
                .font(.callout)
                .foregroundStyle(KeyloomTheme.keyCapInk)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityIdentifier(AccessibilityID.bindingRejectedMessage)
                .accessibilityLabel(message)

            Spacer(minLength: 8)

            Button {
                store.dismissRejectedBinding()
            } label: {
                Image(systemName: "xmark.circle.fill")
                    .foregroundStyle(KeyloomTheme.keyCapInk.opacity(0.7))
            }
            .buttonStyle(.plain)
            .accessibilityIdentifier(AccessibilityID.bindingRejectedDismiss)
            .accessibilityLabel("Dismiss binding warning")
            .accessibilityHint("Hides this message. The keymap on disk is unchanged.")
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .fill(Color.orange.opacity(0.16))
        )
        .overlay(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .stroke(Color.orange.opacity(0.5), lineWidth: 1)
        )
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(AccessibilityID.bindingRejectedBanner)
    }
}

private struct NoAutocapitalizationModifier: ViewModifier {
    func body(content: Content) -> some View {
        #if os(iOS)
        content
            .textInputAutocapitalization(.never)
            .autocorrectionDisabled()
        #else
        content
            .autocorrectionDisabled()
        #endif
    }
}
