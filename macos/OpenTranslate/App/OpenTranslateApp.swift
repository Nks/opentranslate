import SwiftUI

@main
struct OpenTranslateApp: App {
    @NSApplicationDelegateAdaptor private var appDelegate: OpenTranslateAppDelegate
    @State private var host: CoreHost?
    @State private var session: ProviderSessionModel?
    @State private var viewModel: MainViewModel?
    @State private var mainReopener = MainWindowReopener()
    @State private var quickTranslateRuntime: QuickTranslateRuntime?
    @State private var quickTranslateController: QuickTranslateController?
    @State private var settingsBridge: SettingsDataBridge?
    @State private var historyViewModel: HistoryViewModel?
    @State private var documentsViewModel: DocumentsViewModel?
    @State private var trayVisibility = TrayVisibility()
    @State private var activationRelay = AppActivationRelay()
    @State private var closeGate = MainWindowCloseGate()
    @State private var menuController: MenuBarController?
    @State private var startupFailure: String?

    var body: some Scene {
        Window("OpenTranslate Desktop", id: "main") {
            content
                .background {
                    MainWindowReopenRegistration(reopener: mainReopener)
                    MainWindowCloseRegistration(gate: closeGate)
                }
                .task {
                    await start()
                }
        }
        .defaultSize(width: 1100, height: 720)

        Settings {
            if let settingsBridge {
                SettingsWindowView(
                    bridge: settingsBridge,
                    trustRechecker: quickTranslateController,
                    activationRelay: activationRelay
                )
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

        MenuBarExtra(
            "OpenTranslate Desktop",
            systemImage: "character.bubble",
            isInserted: trayInsertion
        ) {
            TrayMenuContent(controller: menuController)
        }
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

    private var trayInsertion: Binding<Bool> {
        Binding(
            get: { trayVisibility.visible },
            set: { trayVisibility.visible = $0 }
        )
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
            let startupSnapshot = try? await madeHost.core.settingsGet()
            trayVisibility.visible = startupSnapshot?.app.showTray ?? true
            let startupShortcuts = startupSnapshot?.app.shortcuts
                ?? SettingsSliceJSON.defaultAppSettings().shortcuts
            let madeController = QuickTranslateController(
                core: madeHost.core,
                trust: SystemAccessibilityTrust(),
                promptStore: UserDefaultsAccessibilityPromptStore(),
                alerts: AppKitQuickTranslateAlerts(),
                keys: AppKitChordKeyMonitor(),
                platform: appGetPlatform()
            )
            quickTranslateController = madeController
            madeController.start(
                accelerator: startupShortcuts.quickTranslate,
                enabled: startupShortcuts.quickTranslateEnabled
            )
            let madeFocus = AppKitMainWindowFocus(reopen: { [mainReopener] in
                mainReopener.reopen?()
            })
            quickTranslateRuntime = QuickTranslateRuntime(
                core: madeHost.core,
                clipboard: PasteboardQuickTranslateClipboard(pasteboard: SystemPasteboard()),
                controller: madeController,
                delivery: QuickTranslateDelivery(
                    focus: madeFocus,
                    mainModel: madeMain
                ),
                activationRelay: activationRelay
            )
            madeHost.events.onShortcutReapply = { [weak madeController] accelerator, enabled in
                madeController?.applyFromSettings(accelerator: accelerator, enabled: enabled)
            }
            madeHost.events.onTrayVisibilityChange = { [weak trayVisibility] visible in
                trayVisibility?.visible = visible
            }
            documentsViewModel = DocumentsViewModel(
                session: madeSession,
                picker: SystemDocumentOpenPanel(),
                revealer: SystemFolderRevealer()
            )
            let madeBridge = SettingsDataBridge(
                core: madeHost.core,
                picker: SystemJSONFilePicker(),
                session: madeSession
            )
            settingsBridge = madeBridge
            historyViewModel = HistoryViewModel(
                core: madeHost.core,
                reopen: { [weak madeMain] entry in
                    Task {
                        await madeMain?.loadHistoryEntry(entry)
                    }
                }
            )
            let madeTerminator = AppKitTerminator()
            closeGate.coordinator = MainWindowCloseCoordinator(
                core: madeHost.core,
                trayVisibility: trayVisibility,
                hider: AppKitMainWindowHide(),
                alerts: AppKitCloseChoiceAlerts(),
                persister: madeBridge,
                terminator: madeTerminator
            )
            menuController = MenuBarController(
                focus: madeFocus,
                core: madeHost.core,
                gate: closeGate,
                terminator: madeTerminator
            )
            appDelegate.closeGate = closeGate
            appDelegate.mainFocus = madeFocus
            await madeSession.bootstrap()
            viewModel = madeMain
        } catch {
            startupFailure = formattedError(error).detail
        }
    }
}
