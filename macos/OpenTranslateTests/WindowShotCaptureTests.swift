import AppKit
import SwiftUI
import XCTest

@MainActor
final class WindowShotCaptureTests: XCTestCase {
    private static let mainSize = CGSize(width: 1100, height: 720)
    private static let settingsSize = CGSize(width: 680, height: 520)
    private static let historySize = CGSize(width: 640, height: 480)
    private static let documentsSize = CGSize(width: 760, height: 600)

    func testCaptureWindowShots() async throws {
        guard let directory = ShotCapture.requestedDirectory() else {
            throw XCTSkip(
                "set OPENTRANSLATE_SHOTS_DIR to an absolute directory to capture window shots"
            )
        }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        try await captureMainShots(into: directory)
        try await captureHistoryShots(into: directory)
        try await captureDocumentShots(into: directory)
        try await captureSettingsShots(into: directory)
    }

    private func capture<V: View>(
        _ view: V,
        title: String,
        named name: String,
        size: CGSize,
        into directory: URL
    ) async throws {
        guard let data = await ShotCapture.pngData(title: title, for: view, size: size) else {
            XCTFail("no bitmap image rep for \(name)")
            return
        }
        try data.write(to: directory.appendingPathComponent("\(name).png"))
    }

    private func configuredCore() -> (MainViewModel, FakeCore) {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate", displayName: "LibreTranslate")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true],
            active: makeSelection(
                providerId: "libretranslate",
                source: .explicit(code: "en"),
                target: "es"
            )
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: shortLanguages()),
        ]
        let (main, _) = makeMainFlow(core: core)
        return (main, core)
    }

    private func shortLanguages() -> [Language] {
        [
            makeLanguage(code: "en", name: "English"),
            makeLanguage(code: "es", name: "Spanish"),
            makeLanguage(code: "fr", name: "French"),
            makeLanguage(code: "de", name: "German"),
            makeLanguage(code: "it", name: "Italian"),
        ]
    }

    private func captureMainShots(into directory: URL) async throws {
        let (main, _) = configuredCore()
        await main.bootstrap()
        main.sourceText = "Good morning, everyone."
        main.translatedText = "Buenos días, a todos."
        try await capture(
            MainView(viewModel: main),
            title: "OpenTranslate Desktop",
            named: "main-configured",
            size: Self.mainSize,
            into: directory
        )

        let emptyCore = FakeCore()
        emptyCore.descriptorsValue = [
            makeDescriptor(id: "google", displayName: "Google Cloud Translation"),
        ]
        emptyCore.snapshotValue = makeSnapshot(enabled: ["google": false])
        let (emptyMain, _) = makeMainFlow(core: emptyCore)
        await emptyMain.bootstrap()
        try await capture(
            MainView(viewModel: emptyMain),
            title: "OpenTranslate Desktop",
            named: "main-no-provider",
            size: Self.mainSize,
            into: directory
        )
    }

    private func captureHistoryShots(into directory: URL) async throws {
        let core = FakeCore()
        core.historyOps.entries = [
            makeHistoryEntry(
                id: "a",
                sourceText: "Good morning, everyone.",
                translatedText: "Buenos días, a todos.",
                sourceLanguageCode: "en",
                targetLanguageCode: "es"
            ),
            makeHistoryEntry(
                id: "b",
                sourceText: "Where is the station?",
                translatedText: "¿Dónde está la estación?",
                sourceLanguageCode: "en",
                targetLanguageCode: "es",
                createdAt: "2026-12-01T08:30:00.000Z"
            ),
            makeHistoryEntry(
                id: "c",
                sourceText: "Thank you very much.",
                translatedText: "Muchas gracias.",
                sourceLanguageCode: "en",
                targetLanguageCode: "fr",
                createdAt: "2026-12-01T09:15:00.000Z"
            ),
        ]
        let history = HistoryViewModel(core: core) { _ in }
        await history.loadEntries()
        try await capture(
            HistoryView(viewModel: history),
            title: "History",
            named: "history-rows",
            size: Self.historySize,
            into: directory
        )

        let emptyHistory = HistoryViewModel(core: FakeCore()) { _ in }
        await emptyHistory.loadEntries()
        try await capture(
            HistoryView(viewModel: emptyHistory),
            title: "History",
            named: "history-empty",
            size: Self.historySize,
            into: directory
        )
    }

    private func captureDocumentShots(into directory: URL) async throws {
        let (viewModel, _, _, _) = await makeDocumentSetup(
            savedTarget: "es",
            languages: [
                makeLanguage(code: "en", name: "English"),
                makeLanguage(code: "es", name: "Spanish"),
            ],
            status: makeDocumentStatus(formats: [".pdf", ".docx", ".txt"])
        )
        await viewModel.drop(items: [.file(path: "/tmp/report.pdf")])
        await viewModel.translateDocument()
        try await capture(
            DocumentsView(viewModel: viewModel),
            title: "Documents",
            named: "documents-translated",
            size: Self.documentsSize,
            into: directory
        )

        let (unsupported, _, _, _) = await makeDocumentSetup(
            status: makeDocumentStatus(
                supported: false,
                message: "Document translation not supported by this provider"
            )
        )
        try await capture(
            DocumentsView(viewModel: unsupported),
            title: "Documents",
            named: "documents-unsupported",
            size: Self.documentsSize,
            into: directory
        )
    }

    private func settingsModel() async -> (SettingsWindowModel, SettingsDataBridge) {
        let (core, bridge) = makeProvidersSetup(
            descriptors: [makeGoogleLikeDescriptor()],
            providersJSON: """
            {"google":{"enabled":true,"authMode":"service-account",\
            "edition":"advanced","location":"us-central1","requestTimeoutMs":20000}}
            """,
            activeId: "google"
        )
        core.secretPresenceOverrides["google"] = true
        await bridge.loadIfNeeded()
        let model = SettingsWindowModel(
            bridge: bridge,
            keyMonitor: StubKeyMonitor(),
            trust: StubTrust()
        )
        await model.reloadAllTabs()
        return (model, bridge)
    }

    private func captureSettingsShots(into directory: URL) async throws {
        let (model, bridge) = await settingsModel()
        try await capture(
            SettingsWindowView(bridge: bridge),
            title: "OpenTranslate Desktop",
            named: "settings-window",
            size: Self.settingsSize,
            into: directory
        )
        try await capture(
            SettingsGeneralTabView(viewModel: model.general),
            title: "OpenTranslate Desktop",
            named: "settings-general",
            size: Self.settingsSize,
            into: directory
        )
        try await capture(
            SettingsProvidersTabView(viewModel: model.providers),
            title: "OpenTranslate Desktop",
            named: "settings-providers",
            size: Self.settingsSize,
            into: directory
        )
        try await capture(
            SettingsShortcutsTabView(viewModel: model.shortcuts),
            title: "OpenTranslate Desktop",
            named: "settings-shortcuts",
            size: Self.settingsSize,
            into: directory
        )
        try await capture(
            SettingsAdvancedTabView(viewModel: model.advanced),
            title: "OpenTranslate Desktop",
            named: "settings-advanced",
            size: Self.settingsSize,
            into: directory
        )
        try await capture(
            SettingsAboutTabView(viewModel: model.about),
            title: "OpenTranslate Desktop",
            named: "settings-about",
            size: Self.settingsSize,
            into: directory
        )
    }
}
