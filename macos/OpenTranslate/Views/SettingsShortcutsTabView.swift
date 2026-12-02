import SwiftUI

struct SettingsShortcutsTabView: View {
    let viewModel: ShortcutsSettingsViewModel

    var body: some View {
        Form {
            Section {
                LabeledContent(ShortcutsSettingsViewModel.shortcutLabel) {
                    ShortcutRecorderView(
                        model: viewModel.recorder,
                        controlName: ShortcutsSettingsViewModel.shortcutLabel
                    )
                    .fixedSize()
                }
                Toggle(
                    ShortcutsSettingsViewModel.enableLabel,
                    isOn: enabledBinding
                )
                .accessibilityIdentifier(ShortcutsSettingsViewModel.enableLabel)
                if viewModel.accessibilityPermissionMissing {
                    Text(ShortcutsSettingsViewModel.accessibilityNote)
                        .accessibilityIdentifier(ShortcutsSettingsViewModel.accessibilityNote)
                    Button(ShortcutsSettingsViewModel.openSettingsButtonTitle) {
                        viewModel.openAccessibilitySettings()
                    }
                    .accessibilityIdentifier(ShortcutsSettingsViewModel.openSettingsButtonTitle)
                }
            } footer: {
                Text(ShortcutsSettingsViewModel.helpText)
                    .accessibilityIdentifier("shortcuts.help")
            }
        }
        .formStyle(.grouped)
        .onAppear {
            viewModel.tabAppeared()
        }
    }

    private var enabledBinding: Binding<Bool> {
        Binding(
            get: { viewModel.quickTranslateEnabled },
            set: { newValue in
                Task {
                    await viewModel.changeEnabled(newValue)
                }
            }
        )
    }
}
