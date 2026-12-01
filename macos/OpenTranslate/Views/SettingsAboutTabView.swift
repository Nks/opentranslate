import AppKit
import SwiftUI

struct SettingsAboutTabView: View {
    let viewModel: AboutSettingsViewModel

    var body: some View {
        Form {
            Section {
                VStack(alignment: .center, spacing: 8) {
                    Image(nsImage: NSApp.applicationIconImage)
                        .resizable()
                        .frame(width: 96, height: 96)
                        .accessibilityHidden(true)
                    Text(AboutSettingsViewModel.appName)
                        .font(.title3.weight(.semibold))
                        .accessibilityIdentifier("about.name")
                    Text(AboutSettingsViewModel.summary)
                        .font(.callout)
                        .foregroundStyle(.secondary)
                        .multilineTextAlignment(.center)
                        .fixedSize(horizontal: false, vertical: true)
                        .accessibilityIdentifier("about.summary")
                    Text(AboutSettingsViewModel.stack)
                        .font(.callout)
                        .foregroundStyle(.secondary)
                        .multilineTextAlignment(.center)
                        .fixedSize(horizontal: false, vertical: true)
                        .accessibilityIdentifier("about.stack")
                }
                .frame(maxWidth: .infinity, alignment: .center)
                .padding(.vertical, 8)
            }
            Section {
                LabeledContent(
                    AboutSettingsViewModel.versionLabel,
                    value: viewModel.version
                )
                .accessibilityIdentifier("about.version")
                LabeledContent(
                    AboutSettingsViewModel.licenseLabel,
                    value: AboutSettingsViewModel.licenseValue
                )
                .accessibilityIdentifier("about.license")
            }
        }
        .formStyle(.grouped)
    }
}
