import Foundation

enum LibreTranslateFixtures {
    static let standardCatalogJSON = """
    [{"code":"en","name":"English","targets":["es","fr","de"]},\
    {"code":"es","name":"Spanish","targets":["en","fr","de"]},\
    {"code":"fr","name":"French","targets":["en","es","de"]},\
    {"code":"de","name":"German","targets":["en","es","fr"]}]
    """

    static let wideCatalogJSON = """
    [{"code":"en","name":"English","targets":["es","pt","de","ru"]},\
    {"code":"es","name":"Spanish","targets":["en","pt","de","ru"]},\
    {"code":"pt","name":"Portuguese","targets":["en","es","de","ru"]},\
    {"code":"de","name":"German","targets":["en","es","pt","ru"]},\
    {"code":"ru","name":"Russian","targets":["en","es","pt","de"]}]
    """

    static let smallCatalogJSON = """
    [{"code":"en","name":"English","targets":["es"]},\
    {"code":"es","name":"Spanish","targets":["en"]}]
    """

    static let emptyCatalogJSON = "[]"

    static let frontendSettingsJSON =
        #"{"filesTranslation":false,"supportedFilesFormat":[]}"#

    static func catalogRoute(_ catalogJSON: String) -> FakeTranslationServer.Route {
        FakeTranslationServer.Route(
            match: "GET /languages",
            status: 200,
            headers: [:],
            body: .json(catalogJSON)
        )
    }

    static var frontendSettingsRoute: FakeTranslationServer.Route {
        FakeTranslationServer.Route(
            match: "GET /frontend/settings",
            status: 200,
            headers: [:],
            body: .json(frontendSettingsJSON)
        )
    }

    static func translateRoute(bodyJSON: String) -> FakeTranslationServer.Route {
        FakeTranslationServer.Route(
            match: "POST /translate",
            status: 200,
            headers: [:],
            body: .json(bodyJSON)
        )
    }

    static func translatedDetected(text: String, language: String) -> String {
        """
        {"translatedText":"\(text)","detectedLanguage":{"language":"\(language)"}}
        """
    }

    static func translateFailureRoute(status: Int, errorJSON: String) -> FakeTranslationServer.Route {
        FakeTranslationServer.Route(
            match: "POST /translate",
            status: status,
            headers: [:],
            body: .json(errorJSON)
        )
    }

    static let translatedHolaDetectedSpanish = """
    {"translatedText":"Hola","detectedLanguage":{"language":"es","confidence":0.9}}
    """

    static let translatedGuauDetectedSpanish = """
    {"translatedText":"Guau","detectedLanguage":{"language":"es","confidence":0.9}}
    """

    static let translatedHolaWithoutDetection = #"{"translatedText":"Hola"}"#

    static let translatedGuauWithoutDetection = #"{"translatedText":"Guau"}"#

    static let fileFormatRejectionJSON = #"{"error":"File format not supported"}"#

    static var standardBaseRoutes: [FakeTranslationServer.Route] {
        [catalogRoute(standardCatalogJSON), frontendSettingsRoute]
    }

    static var wideBaseRoutes: [FakeTranslationServer.Route] {
        [catalogRoute(wideCatalogJSON), frontendSettingsRoute]
    }

    static var smallBaseRoutes: [FakeTranslationServer.Route] {
        [catalogRoute(smallCatalogJSON), frontendSettingsRoute]
    }

    static func standardBootRoutes(detectedLanguage: String) -> [FakeTranslationServer.Route] {
        standardBaseRoutes + [
            translateRoute(
                bodyJSON: translatedDetected(text: "Hola mundo", language: detectedLanguage)
            ),
        ]
    }

    static let sourceArrow = " \u{2192} "
    static let metaSeparator = " \u{00B7} "

    static func historyMetaLine(source: String, target: String, provider: String) -> String {
        source + sourceArrow + target + metaSeparator + provider + metaSeparator
    }
}
