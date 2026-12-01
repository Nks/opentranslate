import SwiftUI

struct TrayMenuContent: View {
    let controller: MenuBarController?

    var body: some View {
        ForEach(TrayMenuEntry.allCases, id: \.self) { entry in
            switch entry {
            case .openMain:
                trayButton(entry) {
                    controller?.openMainWindow()
                }
            case .quickTranslate:
                trayButton(entry) {
                    controller?.triggerQuickTranslate()
                }
            case .separator:
                Divider()
            case .quit:
                trayButton(entry) {
                    controller?.quit()
                }
            }
        }
    }

    private func trayButton(
        _ entry: TrayMenuEntry,
        action: @escaping () -> Void
    ) -> some View {
        Button(entry.label, action: action)
            .accessibilityIdentifier(entry.accessibilityIdentifier)
    }
}
