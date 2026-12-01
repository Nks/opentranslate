import AppKit
import SwiftUI

struct MainWindowCloseRegistration: View {
    let gate: MainWindowCloseGate

    var body: some View {
        MainWindowCloseInstallerRepresentable(gate: gate)
            .frame(width: 0, height: 0)
    }
}

private struct MainWindowCloseInstallerRepresentable: NSViewRepresentable {
    let gate: MainWindowCloseGate

    func makeNSView(context: Context) -> MainWindowCloseInstallerView {
        MainWindowCloseInstallerView(gate: gate)
    }

    func updateNSView(_ nsView: MainWindowCloseInstallerView, context: Context) {
        nsView.installOnCurrentWindow()
    }
}

@MainActor
final class MainWindowCloseInstallerView: NSView {
    private let gate: MainWindowCloseGate

    init(gate: MainWindowCloseGate) {
        self.gate = gate
        super.init(frame: .zero)
    }

    required init?(coder: NSCoder) {
        nil
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        installOnCurrentWindow()
    }

    func installOnCurrentWindow() {
        if let window {
            MainWindowCloseDelegateInstaller.install(gate: gate, on: window)
        }
    }
}
