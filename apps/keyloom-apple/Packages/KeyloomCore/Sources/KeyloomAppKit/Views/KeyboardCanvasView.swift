import KeyloomFFI
import SwiftUI

/// Interactive visual keyboard canvas rendering physical `info.json` geometry
/// with pinch-to-zoom, hover highlighting, touch selection, and Apple Pencil
/// interactions (Pencil 2 double-tap, Pencil Pro squeeze & hover).
public struct KeyboardCanvasView: View {
    @Bindable var store: EditorStore
    @State private var pinchBaseline: CGFloat?
    @FocusState private var isBoardFocused: Bool

    private let baseUnit: CGFloat = 50
    private let keyGap: CGFloat = 5
    private let boardPadding: CGFloat = 24

    public init(store: EditorStore) {
        self.store = store
    }

    private var previewChangedIndexes: Set<Int> {
        guard let preview = store.quickPreview else { return [] }
        return Set(preview.changes.map { Int($0.index) })
    }

    public var body: some View {
        let unit = store.zoomScale * baseUnit
        let boardWidth = CGFloat(store.layoutExtent.width) * unit + boardPadding * 2
        let boardHeight = CGFloat(store.layoutExtent.height) * unit + boardPadding * 2
        let changedIndexes = previewChangedIndexes
        let spokenKeys = store.spokenKeyDescriptions

        ScrollView([.horizontal, .vertical]) {
            ZStack(alignment: .topLeading) {
                Color.clear
                    .frame(width: boardWidth, height: boardHeight)

                ForEach(store.physicalKeys, id: \.index) { key in
                    let idx = Int(key.index)
                    let width = max(22, CGFloat(key.w) * unit - keyGap)
                    let height = max(22, CGFloat(key.h) * unit - keyGap)
                    let centerX = boardPadding + CGFloat(key.centerX) * unit
                    let centerY = boardPadding + CGFloat(key.centerY) * unit
                    let label = store.keyCapLabel(at: idx)
                    let isSelected = store.selectedKeyIndex == idx
                    let isHovered = store.hoveredKeyIndex == idx
                    let isPreviewChanged = changedIndexes.contains(idx)

                    KeycapButton(
                        index: idx,
                        label: label,
                        spoken: spokenKeys[idx] ?? KeySpokenDescription(
                            label: "Key \(idx + 1)",
                            hint: "No binding on this layer."
                        ),
                        width: width,
                        height: height,
                        isSelected: isSelected,
                        isHovered: isHovered,
                        isPreviewChanged: isPreviewChanged,
                        onSelect: {
                            store.selectKey(idx)
                            // Clicking a key leaves keyboard focus on the board so
                            // the next arrow press still moves, like the GPUI editor.
                            isBoardFocused = true
                        },
                        onHoverChanged: { hovering in
                            if hovering {
                                store.hoveredKeyIndex = idx
                            } else if store.hoveredKeyIndex == idx {
                                store.hoveredKeyIndex = nil
                            }
                        }
                    )
                    .position(x: centerX, y: centerY)
                }
            }
            .frame(width: boardWidth, height: boardHeight)
            // The board itself owns keyboard focus so Left and Right move the
            // selection, matching the GPUI editor's board key context. Selecting a
            // key hands focus back here, so the next arrow still moves.
            .focusable()
            .focused($isBoardFocused)
            .focusEffectDisabled()
            .modifier(BoardMoveCommandModifier(store: store))
        }
        .background(KeyloomTheme.boardSurface)
        .gesture(
            MagnifyGesture()
                .onChanged { value in
                    if pinchBaseline == nil {
                        pinchBaseline = store.zoomScale
                    }
                    if let base = pinchBaseline {
                        store.setZoom(base * value.magnification)
                    }
                }
                .onEnded { _ in
                    pinchBaseline = nil
                }
        )
        .modifier(PencilInteractionModifier(store: store))
        .popover(isPresented: $store.showPencilQuickPalette) {
            PencilQuickPaletteView(store: store)
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(AccessibilityID.board)
        .accessibilityLabel("Keyboard layout")
        .accessibilityHint("Use the left and right arrow keys to move between keys.")
    }
}

private struct KeycapButton: View {
    let index: Int
    let label: String
    let spoken: KeySpokenDescription
    let width: CGFloat
    let height: CGFloat
    let isSelected: Bool
    let isHovered: Bool
    let isPreviewChanged: Bool
    let onSelect: () -> Void
    let onHoverChanged: (Bool) -> Void

    private var fillColor: Color {
        if isSelected {
            return KeyloomTheme.keyCapSelected
        }
        if isPreviewChanged {
            return KeyloomTheme.keyCapPreviewChanged
        }
        if isHovered {
            return KeyloomTheme.keyCapHovered
        }
        return KeyloomTheme.keyCapDefault
    }

    private var borderColor: Color {
        if isSelected {
            return KeyloomTheme.accent
        }
        if isPreviewChanged {
            return Color.mint
        }
        return KeyloomTheme.keyCapBorder
    }

    var body: some View {
        Button(action: onSelect) {
            Text(label)
                .font(.caption.weight(isSelected ? .semibold : .regular))
                .fontDesign(.rounded)
                .foregroundStyle(KeyloomTheme.keyCapInk)
                .lineLimit(2)
                .minimumScaleFactor(0.6)
                .multilineTextAlignment(.center)
                .frame(width: width, height: height)
                .background(
                    RoundedRectangle(cornerRadius: 7, style: .continuous)
                        .fill(fillColor)
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 7, style: .continuous)
                        .stroke(borderColor, lineWidth: isSelected ? 2 : 1)
                )
        }
        .buttonStyle(.plain)
        .onHover(perform: onHoverChanged)
        .modifier(PlatformHoverEffectModifier())
        .accessibilityIdentifier(AccessibilityID.key(index))
        .accessibilityLabel(spoken.label)
        .accessibilityHint(spoken.hint)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }
}

/// Arrow-key movement on the board, matching the GPUI editor's Left/Right
/// bindings. The board owns focus so navigation keeps working after a key is
/// selected; the inspector fields keep their own caret handling.
private struct BoardMoveCommandModifier: ViewModifier {
    @Bindable var store: EditorStore

    func body(content: Content) -> some View {
        #if os(macOS)
        content.onMoveCommand { direction in
            switch direction {
            case .left:
                store.selectPreviousKey()
            case .right:
                store.selectNextKey()
            default:
                break
            }
        }
        #else
        content
            .onKeyPress(.leftArrow) {
                store.selectPreviousKey()
                return .handled
            }
            .onKeyPress(.rightArrow) {
                store.selectNextKey()
                return .handled
            }
        #endif
    }
}

private struct PlatformHoverEffectModifier: ViewModifier {
    func body(content: Content) -> some View {
        #if os(iOS)
        content.hoverEffect(.highlight)
        #else
        content
        #endif
    }
}

/// Attaches Apple Pencil 2 double-tap and Apple Pencil Pro squeeze actions on iPadOS 17.5+.
private struct PencilInteractionModifier: ViewModifier {
    @Bindable var store: EditorStore

    func body(content: Content) -> some View {
        #if os(iOS)
        if #available(iOS 17.5, *) {
            content
                .onPencilDoubleTap { _ in
                    store.handlePencilDoubleTap()
                }
                .onPencilSqueeze { phase in
                    if case .ended = phase {
                        store.handlePencilSqueeze()
                    }
                }
        } else {
            content
        }
        #else
        content
        #endif
    }
}

private struct PencilQuickPaletteView: View {
    @Bindable var store: EditorStore

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Quick Pencil Actions")
                .font(.headline)

            Button("Toggle Pencil Mode (\(store.pencilToolMode.label))") {
                store.handlePencilDoubleTap()
                store.showPencilQuickPalette = false
            }

            if store.selectedKeyIndex != nil {
                Button("Set Selected Key to Transparent (&trans)") {
                    store.applyBinding("&trans")
                    store.showPencilQuickPalette = false
                }
                Button("Set Selected Key to Do Nothing (&none)") {
                    store.applyBinding("&none")
                    store.showPencilQuickPalette = false
                }
            }

            Divider()

            Button("Undo") {
                store.undo()
                store.showPencilQuickPalette = false
            }
            .disabled(!store.canUndo)

            Button("Redo") {
                store.redo()
                store.showPencilQuickPalette = false
            }
            .disabled(!store.canRedo)
        }
        .padding()
        .frame(minWidth: 240)
    }
}
