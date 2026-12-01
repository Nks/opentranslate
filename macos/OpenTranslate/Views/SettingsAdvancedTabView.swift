import SwiftUI

struct SettingsAdvancedTabView: View {
    let viewModel: AdvancedSettingsViewModel

    var body: some View {
        Form {
            Section {
                LabeledContent(AdvancedSettingsViewModel.timeoutLabel) {
                    timeoutControl
                }
            }
            Section {
                resetButton
            } footer: {
                Text(AdvancedSettingsViewModel.resetHelperText)
                    .accessibilityIdentifier(AdvancedSettingsViewModel.resetHelperIdentifier)
            }
        }
        .formStyle(.grouped)
        .sheet(isPresented: resetDialogBinding) {
            resetDialog
        }
    }

    private var resetDialog: some View {
        VStack(spacing: 16) {
            Text(AdvancedSettingsViewModel.resetDialogTitle)
                .font(.headline)
            Text(AdvancedSettingsViewModel.resetDialogBody)
                .multilineTextAlignment(.center)
                .accessibilityIdentifier(AdvancedSettingsViewModel.resetDialogBodyIdentifier)
            HStack(spacing: 12) {
                cancelButton
                confirmButton
            }
        }
        .padding(24)
        .frame(width: 420)
        .interactiveDismissDisabled(viewModel.resetting)
    }

    private var timeoutControl: some View {
        HStack(spacing: 8) {
            TextField(
                AdvancedSettingsViewModel.timeoutLabel,
                value: timeoutOptionalBinding,
                format: .number
            )
            .labelsHidden()
            .frame(width: 120)
            .accessibilityLabel(AdvancedSettingsViewModel.timeoutName)
            .accessibilityIdentifier(AdvancedSettingsViewModel.timeoutName)
            Stepper(
                AdvancedSettingsViewModel.timeoutName,
                value: timeoutStepperBinding,
                step: 1
            )
            .labelsHidden()
            .accessibilityLabel(AdvancedSettingsViewModel.timeoutName)
            .accessibilityIdentifier("Request timeout stepper")
        }
    }

    private var resetButton: some View {
        Button {
            viewModel.openResetDialog()
        } label: {
            Text(AdvancedSettingsViewModel.resetButtonLabel)
        }
        .buttonStyle(.bordered)
        .tint(.red)
        .accessibilityLabel(AdvancedSettingsViewModel.resetButtonLabel)
        .accessibilityIdentifier(AdvancedSettingsViewModel.resetButtonIdentifier)
    }

    private var cancelButton: some View {
        Button(role: .cancel) {
            viewModel.cancelReset()
        } label: {
            Text(AdvancedSettingsViewModel.resetCancelLabel)
        }
        .disabled(viewModel.resetting)
        .keyboardShortcut(.cancelAction)
        .accessibilityLabel(AdvancedSettingsViewModel.resetCancelLabel)
        .accessibilityIdentifier(AdvancedSettingsViewModel.resetCancelIdentifier)
    }

    private var confirmButton: some View {
        Button(role: .destructive) {
            Task {
                await viewModel.confirmReset()
            }
        } label: {
            if viewModel.resetting {
                HStack(spacing: 6) {
                    ProgressView()
                        .controlSize(.small)
                    Text(AdvancedSettingsViewModel.resetConfirmLabel)
                }
            } else {
                Text(AdvancedSettingsViewModel.resetConfirmLabel)
            }
        }
        .disabled(viewModel.resetting)
        .accessibilityLabel(AdvancedSettingsViewModel.resetConfirmLabel)
        .accessibilityIdentifier(AdvancedSettingsViewModel.resetConfirmIdentifier)
    }

    private var timeoutOptionalBinding: Binding<Double?> {
        Binding(
            get: { viewModel.timeoutValue },
            set: { newValue in
                Task {
                    await viewModel.changeTimeout(value: newValue)
                }
            }
        )
    }

    private var timeoutStepperBinding: Binding<Double> {
        Binding(
            get: { viewModel.timeoutValue ?? 0 },
            set: { newValue in
                Task {
                    await viewModel.changeTimeout(value: newValue)
                }
            }
        )
    }

    private var resetDialogBinding: Binding<Bool> {
        Binding(
            get: { viewModel.resetDialogOpen },
            set: { newValue in
                if newValue {
                    viewModel.openResetDialog()
                } else {
                    viewModel.cancelReset()
                }
            }
        )
    }
}
