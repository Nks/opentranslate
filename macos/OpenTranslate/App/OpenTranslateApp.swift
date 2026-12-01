import SwiftUI

@main
struct OpenTranslateApp: App {
    @State private var host: CoreHost?
    @State private var viewModel: MainViewModel?
    @State private var settingsBridge: SettingsDataBridge?
    @State private var startupFailure: String?

    var body: some Scene {
        WindowGroup {
            content
                .task {
                    await start()
                }
        }
        .defaultSize(width: 1100, height: 720)

        Settings {
            if let settingsBridge {
                SettingsWindowView(bridge: settingsBridge)
            } else {
                ProgressView()
                    .frame(width: 520, height: 380)
            }
        }
        .defaultSize(width: 680, height: 520)
    }

    @ViewBuilder
    private var content: some View {
        if let viewModel {
            MainView(viewModel: viewModel)
        } else if let startupFailure {
            ContentUnavailableView(
                "Error",
                image: "exclamationmark.triangle",
                description: Text(startupFailure)
            )
        } else {
            ProgressView()
                .frame(minWidth: 800, minHeight: 560)
        }
    }

    private func start() async {
        guard viewModel == nil, startupFailure == nil else {
            return
        }
        do {
            let madeHost = try CoreHost.makeProduction()
            host = madeHost
            viewModel = MainViewModel(core: madeHost.core)
            settingsBridge = SettingsDataBridge(
                core: madeHost.core,
                picker: SystemJSONFilePicker()
            )
        } catch {
            startupFailure = formattedError(error).detail
        }
    }
}
