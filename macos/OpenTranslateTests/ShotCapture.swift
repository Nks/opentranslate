import AppKit
import SwiftUI

enum ShotCapture {
    static func requestedDirectory() -> URL? {
        let raw = ProcessInfo.processInfo.environment["OPENTRANSLATE_SHOTS_DIR"] ?? ""
        guard raw.hasPrefix("/") else {
            return nil
        }
        return URL(fileURLWithPath: raw, isDirectory: true)
    }

    @MainActor
    static func pngData<V: View>(
        title: String,
        for view: V,
        size: CGSize
    ) async -> Data? {
        let rooted = view
            .frame(width: size.width, height: size.height)
            .background(Color(nsColor: .windowBackgroundColor))
        let hosting = NSHostingView(rootView: rooted)
        hosting.frame = NSRect(origin: .zero, size: size)
        let stage = NSWindow(
            contentRect: NSRect(origin: .zero, size: size),
            styleMask: [.titled, .closable, .miniaturizable],
            backing: .buffered,
            defer: true
        )
        stage.isReleasedWhenClosed = false
        stage.title = title
        stage.toolbarStyle = .unified
        let shotAppearance = NSAppearance(named: .aqua)
        stage.appearance = shotAppearance
        hosting.appearance = shotAppearance
        stage.contentView = hosting
        stage.defaultButtonCell = nil
        stage.setFrameTopLeftPoint(NSPoint(x: -30_000, y: 0))
        stage.makeKeyAndOrderFront(nil)
        hosting.layoutSubtreeIfNeeded()
        try? await Task.sleep(nanoseconds: 450_000_000)
        hosting.layoutSubtreeIfNeeded()
        var png: Data?
        shotAppearance?.performAsCurrentDrawingAppearance {
            guard let frameView = hosting.superview else {
                return
            }
            guard let rep = frameView.bitmapImageRepForCachingDisplay(in: frameView.bounds) else {
                return
            }
            frameView.cacheDisplay(in: frameView.bounds, to: rep)
            png = rep.representation(using: .png, properties: [:])
        }
        stage.close()
        return png
    }
}
