import SwiftUI

struct EmptyCatalogStateView: View {
    @Environment(\.openSettings) private var openSettings

    var body: some View {
        ContentUnavailableView {
            Label("This provider has no languages", systemImage: "text.badge.minus")
                .accessibilityIdentifier("Provider returned no languages")
        } description: {
            Text(LanguageSelectorView.emptyCatalogReason)
        } actions: {
            Button {
                openSettings()
            } label: {
                Label("Open Settings", systemImage: "gearshape")
            }
            .help("Open settings to pick another provider")
            .accessibilityIdentifier("Open settings to pick another provider")
        }
    }
}
