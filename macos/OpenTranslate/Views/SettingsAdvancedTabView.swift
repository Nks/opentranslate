import SwiftUI

struct SettingsAdvancedTabView: View {
    let viewModel: AdvancedSettingsViewModel

    @FocusState private var timeoutFocused: Bool

    var body: some View {
        Form {
            Section {
                LabeledContent(AdvancedSettingsViewModel.timeoutLabel) {
                    timeoutControl
                }
            }
            Section {
                HStack(spacing: 8) {
                    resetButton
                    if viewModel.resetting {
                        ProgressView()
                            .controlSize(.small)
                    }
                }
            } footer: {
                Text(AdvancedSettingsViewModel.resetHelperText)
                    .accessibilityIdentifier(AdvancedSettingsViewModel.resetHelperIdentifier)
            }
        }
        .formStyle(.grouped)
        .alert(
            Text(AdvancedSettingsViewModel.resetDialogTitle),
            isPresented: resetDialogBinding
        ) {
            Button(AdvancedSettingsViewModel.resetConfirmLabel, role: .destructive) {
                Task {
                    await viewModel.confirmReset()
                }
            }
            Button(AdvancedSettingsViewModel.resetCancelLabel, role: .cancel) {
                viewModel.cancelReset()
            }
        } message: {
            Text(AdvancedSettingsViewModel.resetDialogBody)
                .accessibilityIdentifier(AdvancedSettingsViewModel.resetDialogBodyIdentifier)
        }
    }

    private var timeoutControl: some View {
        HStack(spacing: 8) {
            TextField(
                AdvancedSettingsViewModel.timeoutLabel,
                value: timeoutOptionalBinding,
                format: .number.grouping(.never)
            )
            .labelsHidden()
            .frame(width: 120)
            .focused($timeoutFocused)
            .onSubmit {
                commitTimeoutField()
            }
            .onChange(of: timeoutFocused) { _, isFocused in
                if !isFocused {
                    commitTimeoutField()
                }
            }
            .accessibilityLabel(AdvancedSettingsViewModel.timeoutName)
            .accessibilityIdentifier(AdvancedSettingsViewModel.timeoutName)
            Stepper(
                AdvancedSettingsViewModel.timeoutName,
                value: timeoutStepperBinding,
                in: AdvancedSettingsViewModel.timeoutRange,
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
        .disabled(viewModel.resetting)
        .accessibilityLabel(AdvancedSettingsViewModel.resetButtonLabel)
        .accessibilityIdentifier(AdvancedSettingsViewModel.resetButtonIdentifier)
    }

    private var timeoutOptionalBinding: Binding<UInt32?> {
        Binding(
            get: { viewModel.displayedTimeoutValue },
            set: { newValue in
                viewModel.beginTimeoutEdit(value: newValue)
            }
        )
    }

    private func commitTimeoutField() {
        Task {
            await viewModel.commitTimeoutEdit()
        }
    }

    private var timeoutStepperBinding: Binding<UInt32> {
        Binding(
            get: {
                AdvancedSettingsViewModel.timeoutRange.stepperValue(
                    for: viewModel.timeoutValue
                )
            },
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
