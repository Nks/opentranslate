import SwiftUI

struct ProviderUnavailableStateView: View {
    let reason: String

    @Environment(\.openSettings) private var openSettings

    var body: some View {
        ContentUnavailableView {
            Label("Provider unavailable", systemImage: "exclamationmark.triangle")
                .accessibilityIdentifier("Provider unavailable")
        } description: {
            Text(reason)
        } actions: {
            Button {
                openSettings()
            } label: {
                Label("Open Settings", systemImage: "gearshape")
            }
            .help("Open settings to fix the provider or pick another one")
            .accessibilityIdentifier("Open settings for unavailable provider")
        }
    }
}
