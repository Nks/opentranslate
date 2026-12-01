import SwiftUI

enum SettingsTab: Hashable {
    case general
    case providers
    case shortcuts
    case advanced
    case about

    var title: String {
        switch self {
        case .general:
            return "General"
        case .providers:
            return "Providers"
        case .shortcuts:
            return "Shortcuts"
        case .advanced:
            return "Advanced"
        case .about:
            return "About"
        }
    }
}

struct SettingsWindowView: View {
    let bridge: SettingsDataBridge
    @State private var generalViewModel: GeneralSettingsViewModel
    @State private var providersViewModel: ProvidersSettingsViewModel
    @State private var selection: SettingsTab = .general

    init(bridge: SettingsDataBridge) {
        self.bridge = bridge
        _generalViewModel = State(initialValue: GeneralSettingsViewModel(bridge: bridge))
        _providersViewModel = State(initialValue: ProvidersSettingsViewModel(bridge: bridge))
    }

    var body: some View {
        VStack(spacing: 0) {
            header
            if let note = bridge.readOnlyNote {
                Text(note)
                    .font(.callout)
                    .foregroundStyle(.red)
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 16)
                    .padding(.bottom, 8)
                    .accessibilityLabel("Settings read-only notice")
                    .accessibilityIdentifier("Settings read-only notice")
            }
            Divider()
            TabView(selection: $selection) {
                SettingsGeneralTabView(viewModel: generalViewModel)
                    .tabItem {
                        Text(SettingsTab.general.title)
                            .accessibilityIdentifier(SettingsTab.general.title)
                    }
                    .tag(SettingsTab.general)
                SettingsProvidersTabView(viewModel: providersViewModel)
                    .tabItem {
                        Text(SettingsTab.providers.title)
                            .accessibilityIdentifier(SettingsTab.providers.title)
                    }
                    .tag(SettingsTab.providers)
                SettingsPlaceholderTabView(
                    message: "Shortcuts settings are coming in a later build.",
                    identifier: "Shortcuts placeholder"
                )
                .tabItem {
                    Text(SettingsTab.shortcuts.title)
                        .accessibilityIdentifier(SettingsTab.shortcuts.title)
                }
                .tag(SettingsTab.shortcuts)
                SettingsPlaceholderTabView(
                    message: "Advanced settings are coming in a later build.",
                    identifier: "Advanced placeholder"
                )
                .tabItem {
                    Text(SettingsTab.advanced.title)
                        .accessibilityIdentifier(SettingsTab.advanced.title)
                }
                .tag(SettingsTab.advanced)
                SettingsPlaceholderTabView(
                    message: "About information is coming in a later build.",
                    identifier: "About placeholder"
                )
                .tabItem {
                    Text(SettingsTab.about.title)
                        .accessibilityIdentifier(SettingsTab.about.title)
                }
                .tag(SettingsTab.about)
            }
            .padding(12)
        }
        .frame(minWidth: 680, minHeight: 520)
        .overlay(alignment: .topTrailing) {
            ToastOverlayView(
                toasts: bridge.toasts,
                onDismiss: { id in
                    bridge.dismissToast(id)
                }
            )
        }
        .onAppear {
            Task {
                await providersViewModel.reload()
            }
        }
        .onDisappear {
            bridge.markStale()
            providersViewModel.clearTypedSecrets()
        }
    }

    private var header: some View {
        HStack(spacing: 12) {
            Text("Settings")
                .font(.title2.weight(.semibold))
                .accessibilityIdentifier("Settings")
            Spacer()
            if let message = bridge.saveMessage {
                Text(message)
                    .font(.caption)
                    .foregroundStyle(message.hasPrefix("Error") ? Color.red : Color.green)
                    .textSelection(.enabled)
                    .accessibilityIdentifier("Save message")
            }
        }
        .padding(12)
    }
}

struct SettingsPlaceholderTabView: View {
    let message: String
    let identifier: String

    var body: some View {
        Text(message)
            .font(.callout)
            .foregroundStyle(.secondary)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .padding(20)
            .accessibilityIdentifier(identifier)
    }
}
