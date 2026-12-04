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
    private let activationRelay: AppActivationRelay
    @State private var model: SettingsWindowModel
    @State private var selection: SettingsTab = .general

    init(
        bridge: SettingsDataBridge,
        keyMonitor: any ShortcutKeyMonitoring = AppKitShortcutKeyMonitor(),
        trustRechecker: (any QuickTranslateTrustRechecking)? = nil,
        activationRelay: AppActivationRelay = AppActivationRelay()
    ) {
        self.bridge = bridge
        self.activationRelay = activationRelay
        _model = State(initialValue: SettingsWindowModel(
            bridge: bridge,
            keyMonitor: keyMonitor,
            trustRechecker: trustRechecker,
            activationRelay: activationRelay
        ))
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
                    .accessibilityValue(note)
                    .accessibilityIdentifier("Settings read-only notice")
            }
            Divider()
            TabView(selection: $selection) {
                SettingsGeneralTabView(viewModel: model.general)
                    .tabItem {
                        Text(SettingsTab.general.title)
                            .accessibilityIdentifier(SettingsTab.general.title)
                    }
                    .tag(SettingsTab.general)
                SettingsProvidersTabView(viewModel: model.providers)
                    .tabItem {
                        Text(SettingsTab.providers.title)
                            .accessibilityIdentifier(SettingsTab.providers.title)
                    }
                    .tag(SettingsTab.providers)
                SettingsShortcutsTabView(viewModel: model.shortcuts)
                    .tabItem {
                        Text(SettingsTab.shortcuts.title)
                            .accessibilityIdentifier(SettingsTab.shortcuts.title)
                    }
                    .tag(SettingsTab.shortcuts)
                SettingsAdvancedTabView(viewModel: model.advanced)
                    .tabItem {
                        Text(SettingsTab.advanced.title)
                            .accessibilityIdentifier(SettingsTab.advanced.title)
                    }
                    .tag(SettingsTab.advanced)
                SettingsAboutTabView(viewModel: model.about)
                    .tabItem {
                        Text(SettingsTab.about.title)
                            .accessibilityIdentifier(SettingsTab.about.title)
                    }
                    .tag(SettingsTab.about)
            }
            .onChange(of: selection) { _, _ in
                commitPendingEdits()
            }
        }
        .frame(minWidth: 680, minHeight: 520)
        .alert(
            Text(bridge.alertNotice?.title ?? SettingsDataBridge.errorTitle),
            isPresented: alertBinding,
            actions: {
                Button("OK") {
                    bridge.dismissAlert()
                }
            },
            message: {
                if let notice = bridge.alertNotice {
                    Text(notice.message)
                }
            }
        )
        .onAppear {
            bridge.syncReadOnlyNote()
            model.registerActivationRefresh()
            Task {
                await model.reloadAllTabs()
            }
        }
        .onDisappear {
            commitPendingEdits()
            model.unregisterActivationRefresh()
            bridge.dismissAlert()
            bridge.markStale()
            model.providers.clearTypedSecrets()
            model.shortcuts.recorder.cancelRecording()
        }
    }

    private func commitPendingEdits() {
        Task {
            await model.commitPendingEdits()
        }
    }

    private var header: some View {
        HStack(spacing: 12) {
            Spacer()
            if let notice = bridge.statusNotice {
                Text(notice)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .textSelection(.enabled)
                    .accessibilityLabel("Settings status")
                    .accessibilityValue(notice)
                    .accessibilityIdentifier("Settings status notice")
            }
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

    private var alertBinding: Binding<Bool> {
        Binding(
            get: {
                bridge.alertNotice != nil
            },
            set: { presented in
                if !presented {
                    bridge.dismissAlert()
                }
            }
        )
    }
}
