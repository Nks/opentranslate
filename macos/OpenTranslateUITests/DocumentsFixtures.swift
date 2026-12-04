import Foundation

enum DocumentsFixtures {
    static let enRuCatalogJSON = """
    [{"code":"en","name":"English","targets":["ru"]},{"code":"ru","name":"Russian","targets":["en"]}]
    """

    static let sourcePickerCatalogJSON = """
    [{"code":"en","name":"English","targets":["es","ru"]},\
    {"code":"es","name":"Spanish","targets":["en","ru"]},\
    {"code":"ru","name":"Russian","targets":["en"]}]
    """

    static let noTargetCatalogJSON = #"[{"code":"en","name":"English","targets":[]}]"#

    static let txtFormatsJSON = #"[".TXT"]"#
    static let txtOdtFormatsJSON = #"[".TXT","odt"]"#
    static let messyFormatsJSON =
        #"["TXT","pdf","pdf","bad..name","waytoolongextension1234567890"]"#

    static let notesDownloadPath = "/download_file/0b9e.notes.txt"

    static func fileTranslationEnabledRoute(formatsJSON: String) -> FakeTranslationServer.Route {
        FakeTranslationServer.Route(
            match: "GET /frontend/settings",
            status: 200,
            headers: [:],
            body: .json(
                #"{"filesTranslation":true,"supportedFilesFormat":\#(formatsJSON)}"#
            )
        )
    }

    static var fileTranslationDisabledRoute: FakeTranslationServer.Route {
        FakeTranslationServer.Route(
            match: "GET /frontend/settings",
            status: 200,
            headers: [:],
            body: .json(#"{"filesTranslation":false,"supportedFilesFormat":[]}"#)
        )
    }

    static var settingsNotFoundRoute: FakeTranslationServer.Route {
        FakeTranslationServer.Route(
            match: "GET /frontend/settings",
            status: 404,
            headers: [:],
            body: .json(#"{"error":"not found"}"#)
        )
    }

    static var settingsMalformedRoute: FakeTranslationServer.Route {
        FakeTranslationServer.Route(
            match: "GET /frontend/settings",
            status: 200,
            headers: [:],
            body: .text("42")
        )
    }

    static var unauthorizedCatalogRoute: FakeTranslationServer.Route {
        FakeTranslationServer.Route(
            match: "GET /languages",
            status: 401,
            headers: [:],
            body: .json(#"{"error":"Invalid API key"}"#)
        )
    }

    static func translateFileRoute(status: Int, bodyJSON: String) -> FakeTranslationServer.Route {
        FakeTranslationServer.Route(
            match: "POST /translate_file",
            status: status,
            headers: [:],
            body: .json(bodyJSON)
        )
    }

    static var notesUploadedRoute: FakeTranslationServer.Route {
        translateFileRoute(
            status: 200,
            bodyJSON: #"{"translatedFileUrl":"<fake>"# + notesDownloadPath + #""}"#
        )
    }

    static var notesDownloadRoute: FakeTranslationServer.Route {
        FakeTranslationServer.Route(
            match: "GET " + notesDownloadPath,
            status: 200,
            headers: ["Content-Type": "application/octet-stream"],
            body: .text("Bonjour le monde")
        )
    }

    static func enabledBootRoutes(
        catalogJSON: String = enRuCatalogJSON,
        formatsJSON: String = txtFormatsJSON
    ) -> [FakeTranslationServer.Route] {
        [
            LibreTranslateFixtures.catalogRoute(catalogJSON),
            fileTranslationEnabledRoute(formatsJSON: formatsJSON),
        ]
    }
}
