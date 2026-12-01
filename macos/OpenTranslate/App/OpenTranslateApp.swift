import SwiftUI

@main
struct OpenTranslateApp: App {
    @State private var host: CoreHost?
    @State private var session: ProviderSessionModel?
    @State private var viewModel: MainViewModel?
    @State private var mainReopener = MainWindowReopener()
    @State private var quickTranslateRuntime: QuickTranslateRuntime?
    @State private var settingsBridge: SettingsDataBridge?
    @State private var historyViewModel: HistoryViewModel?
    @State private var documentsViewModel: DocumentsViewModel?
    @State private var startupFailure: String?

    var body: some Scene {
        Window("OpenTranslate Desktop", id: "main") {
            content
                .background {
                    MainWindowReopenRegistration(reopener: mainReopener)
                }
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

        Window("History", id: "history") {
            if let historyViewModel {
                HistoryView(viewModel: historyViewModel)
            } else {
                ProgressView()
                    .frame(width: 640, height: 480)
            }
        }
        .defaultSize(width: 640, height: 480)

        Window("Documents", id: "documents") {
            if let documentsViewModel {
                DocumentsView(viewModel: documentsViewModel)
            } else {
                ProgressView()
                    .frame(width: 760, height: 600)
            }
        }
        .defaultSize(width: 760, height: 600)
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
            let madeSession = ProviderSessionModel(core: madeHost.core)
            session = madeSession
            let madeMain = MainViewModel(session: madeSession)
            let madeController = QuickTranslateController(
                core: madeHost.core,
                trust: SystemAccessibilityTrust(),
                alerts: AppKitQuickTranslateAlerts(),
                keys: AppKitChordKeyMonitor(),
                platform: appGetPlatform()
            )
            let startupShortcuts = (try? await madeHost.core.settingsGet())?.app.shortcuts
                ?? SettingsSliceJSON.defaultAppSettings().shortcuts
            madeController.start(
                accelerator: startupShortcuts.quickTranslate,
                enabled: startupShortcuts.quickTranslateEnabled
            )
            quickTranslateRuntime = QuickTranslateRuntime(
                core: madeHost.core,
                clipboard: PasteboardQuickTranslateClipboard(pasteboard: SystemPasteboard()),
                controller: madeController,
                delivery: QuickTranslateDelivery(
                    focus: AppKitMainWindowFocus(reopen: { [mainReopener] in
                        mainReopener.reopen?()
                    }),
                    mainModel: madeMain
                )
            )
            madeHost.events.onShortcutReapply = { [weak madeController] accelerator, enabled in
                madeController?.applyFromSettings(accelerator: accelerator, enabled: enabled)
            }
            documentsViewModel = DocumentsViewModel(
                session: madeSession,
                picker: SystemDocumentOpenPanel(),
                revealer: SystemFolderRevealer()
            )
            settingsBridge = SettingsDataBridge(
                core: madeHost.core,
                picker: SystemJSONFilePicker(),
                session: madeSession
            )
            historyViewModel = HistoryViewModel(
                core: madeHost.core,
                reopen: { [weak madeMain] entry in
                    Task {
                        await madeMain?.loadHistoryEntry(entry)
                    }
                }
            )
            await madeSession.bootstrap()
            viewModel = madeMain
        } catch {
            startupFailure = formattedError(error).detail
        }
    }
}
