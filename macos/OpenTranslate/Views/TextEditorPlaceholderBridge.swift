import AppKit
import SwiftUI

struct TextEditorPlaceholderBridge: NSViewRepresentable {
    let placeholder: String

    typealias NSViewType = PlaceholderAttachingView

    func makeNSView(context: Context) -> PlaceholderAttachingView {
        PlaceholderAttachingView(placeholder: placeholder)
    }

    func updateNSView(_ nsView: PlaceholderAttachingView, context: Context) {
        nsView.updatePlaceholder(placeholder)
    }
}

@MainActor
final class PlaceholderAttachingView: NSView {
    private var placeholder: String = ""

    init(placeholder: String) {
        self.placeholder = placeholder
        super.init(frame: .zero)
    }

    required init?(coder: NSCoder) {
        nil
    }

    func updatePlaceholder(_ placeholder: String) {
        self.placeholder = placeholder
        applyPlaceholder()
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        guard window != nil else {
            return
        }
        applyPlaceholder()
        DispatchQueue.main.async { [weak self] in
            self?.applyPlaceholder()
        }
    }

    private func applyPlaceholder() {
        guard let window, let content = window.contentView else {
            return
        }
        let ownRect = convert(bounds, to: nil)
        guard !ownRect.isEmpty else {
            return
        }
        if let textView = Self.editorTextView(in: content, behindRect: ownRect) {
            textView.setAccessibilityPlaceholderValue(placeholder)
        }
    }

    private static func editorTextView(in view: NSView, behindRect: NSRect) -> NSTextView? {
        if let textView = view as? NSTextView,
           visibleRect(of: textView).intersects(behindRect) {
            return textView
        }
        for subview in view.subviews {
            if let candidate = editorTextView(in: subview, behindRect: behindRect) {
                return candidate
            }
        }
        return nil
    }

    private static func visibleRect(of textView: NSTextView) -> NSRect {
        let documentRect = textView.convert(textView.bounds, to: nil)
        if let clipView = textView.enclosingScrollView?.contentView {
            return documentRect.intersection(clipView.convert(clipView.bounds, to: nil))
        }
        return documentRect
    }
}
