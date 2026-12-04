import SwiftUI

struct SettingsGeneralTabView: View {
    let viewModel: GeneralSettingsViewModel

    @FocusState private var debounceFocused: Bool

    var body: some View {
        Form {
            Section {
                themeRow
                closeBehaviorRow
                debounceRow
                Toggle(isOn: historyBinding) {
                    Text("Translation history")
                }
                .accessibilityIdentifier("Translation history")
                retentionRow
            }
        }
        .formStyle(.grouped)
    }

    private var themeRow: some View {
        SettingsFieldRow(
            label: "Theme",
            description: nil,
            errorText: nil,
            identifier: "Theme"
        ) {
            Picker(selection: themeBinding) {
                Text("System").tag(Theme.system)
                Text("Light").tag(Theme.light)
                Text("Dark").tag(Theme.dark)
            } label: {
                EmptyView()
            }
            .labelsHidden()
            .fixedSize()
            .accessibilityLabel("Theme")
            .accessibilityIdentifier("Theme")
        }
    }

    private var closeBehaviorRow: some View {
        SettingsFieldRow(
            label: "On window close",
            description: nil,
            errorText: nil,
            identifier: "Close behavior"
        ) {
            Picker(selection: closeBehaviorBinding) {
                Text("Keep Running").tag(CloseBehavior.hide)
                Text("Quit").tag(CloseBehavior.quit)
            } label: {
                EmptyView()
            }
            .labelsHidden()
            .fixedSize()
            .accessibilityLabel("Close behavior")
            .accessibilityIdentifier("Close behavior")
        }
    }

    private var debounceRow: some View {
        SettingsFieldRow(
            label: "Translation debounce (ms)",
            description: nil,
            errorText: nil,
            identifier: "Debounce milliseconds"
        ) {
            HStack(spacing: 8) {
                TextField(
                    "Translation debounce (ms)",
                    value: debounceOptionalBinding,
                    format: .number.grouping(.never)
                )
                .labelsHidden()
                .frame(width: 120)
                .focused($debounceFocused)
                .onSubmit {
                    commitDebounceField()
                }
                .onChange(of: debounceFocused) { _, isFocused in
                    if !isFocused {
                        commitDebounceField()
                    }
                }
                .accessibilityLabel("Debounce milliseconds")
                .accessibilityIdentifier("Debounce milliseconds")
                Stepper(
                    "Debounce milliseconds",
                    value: debounceStepperBinding,
                    in: GeneralSettingsViewModel.debounceRange,
                    step: 1
                )
                .labelsHidden()
                .accessibilityLabel("Debounce milliseconds")
                .accessibilityIdentifier("Debounce milliseconds stepper")
            }
        }
    }

    private var retentionRow: some View {
        SettingsFieldRow(
            label: "History retention",
            description: nil,
            errorText: nil,
            identifier: "History retention mode"
        ) {
            Picker(selection: retentionBinding) {
                Text("Keep forever").tag(HistoryRetentionMode.forever)
                Text("Last 30 days").tag(HistoryRetentionMode.last30Days)
                Text("Last 100 entries").tag(HistoryRetentionMode.last100Entries)
            } label: {
                EmptyView()
            }
            .labelsHidden()
            .fixedSize()
            .accessibilityLabel("History retention mode")
            .accessibilityIdentifier("History retention mode")
        }
    }

    private var themeBinding: Binding<Theme> {
        Binding(
            get: { viewModel.theme },
            set: { newValue in
                Task {
                    await viewModel.changeTheme(to: newValue)
                }
            }
        )
    }

    private var debounceOptionalBinding: Binding<UInt32?> {
        Binding(
            get: { viewModel.displayedDebounceValue },
            set: { newValue in
                viewModel.beginDebounceEdit(value: newValue)
            }
        )
    }

    private func commitDebounceField() {
        Task {
            await viewModel.commitDebounceEdit()
        }
    }

    private var debounceStepperBinding: Binding<UInt32> {
        Binding(
            get: {
                GeneralSettingsViewModel.debounceRange.stepperValue(
                    for: viewModel.debounceValue
                )
            },
            set: { newValue in
                Task {
                    await viewModel.changeDebounce(value: newValue)
                }
            }
        )
    }

    private var historyBinding: Binding<Bool> {
        Binding(
            get: { viewModel.historyEnabled },
            set: { newValue in
                Task {
                    await viewModel.changeHistoryEnabled(newValue)
                }
            }
        )
    }

    private var retentionBinding: Binding<HistoryRetentionMode> {
        Binding(
            get: { viewModel.retentionMode },
            set: { newValue in
                Task {
                    await viewModel.changeRetention(to: newValue)
                }
            }
        )
    }

    private var closeBehaviorBinding: Binding<CloseBehavior> {
        Binding(
            get: { viewModel.closeBehaviorChoice },
            set: { newValue in
                Task {
                    await viewModel.changeCloseBehavior(to: newValue)
                }
            }
        )
    }
}
