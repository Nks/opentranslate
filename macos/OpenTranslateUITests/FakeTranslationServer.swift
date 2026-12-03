import Foundation

enum FakeServerError: Error, CustomStringConvertible {
    case invalidOrigin
    case invalidRouteBody
    case unexpectedStatus(path: String, status: Int)
    case undecodableResponse(path: String)

    var description: String {
        switch self {
        case .invalidOrigin:
            return "fake: the configured fake provider origin is not a URL"
        case .invalidRouteBody:
            return "fake: a scripted route body is not valid JSON"
        case let .unexpectedStatus(path, status):
            return "fake: control path \(path) answered status \(status)"
        case let .undecodableResponse(path):
            return "fake: control path \(path) answered undecodable JSON"
        }
    }
}

struct FakeTranslationServer {
    struct Route {
        enum Body {
            case json(String)
            case text(String)
        }

        let match: String
        let status: Int
        let headers: [String: String]
        let body: Body
    }

    struct RequestLogEntry: Decodable {
        let method: String
        let path: String
    }

    private struct LogResponse: Decodable {
        let entries: [RequestLogEntry]
    }

    private let base: URL
    private let session = URLSession(configuration: .ephemeral)

    init(origin: String) throws {
        guard let url = URL(string: origin), url.scheme != nil, url.host != nil else {
            throw FakeServerError.invalidOrigin
        }
        base = url
    }

    func reset() async throws {
        try await postControl("/__reset", body: Data())
    }

    func script(_ routes: [Route]) async throws {
        try await postControl("/__routes", body: try Self.payload(for: routes))
    }

    func requestLog() async throws -> [RequestLogEntry] {
        let (data, status) = try await session.data(for: URLRequest(url: controlURL("/__log")))
        guard (200..<300).contains(Self.statusCode(of: status)) else {
            throw FakeServerError.unexpectedStatus(path: "/__log", status: Self.statusCode(of: status))
        }
        guard let response = try? JSONDecoder().decode(LogResponse.self, from: data) else {
            throw FakeServerError.undecodableResponse(path: "/__log")
        }
        return response.entries
    }

    private func postControl(_ path: String, body: Data) async throws {
        var request = URLRequest(url: controlURL(path))
        request.httpMethod = "POST"
        request.httpBody = body
        let (_, status) = try await session.data(for: request)
        guard (200..<300).contains(Self.statusCode(of: status)) else {
            throw FakeServerError.unexpectedStatus(path: path, status: Self.statusCode(of: status))
        }
    }

    private func controlURL(_ path: String) -> URL {
        base.appendingPathComponent(path)
    }

    private static func statusCode(of response: URLResponse?) -> Int {
        (response as? HTTPURLResponse)?.statusCode ?? -1
    }

    private static func payload(for routes: [Route]) throws -> Data {
        var entries: [[String: Any]] = []
        for route in routes {
            entries.append([
                "match": route.match,
                "status": route.status,
                "headers": route.headers,
                "body": try bodyValue(route.body),
            ])
        }
        return try JSONSerialization.data(withJSONObject: ["routes": entries])
    }

    private static func bodyValue(_ body: Route.Body) throws -> Any {
        switch body {
        case let .text(text):
            return text
        case let .json(text):
            guard let data = text.data(using: .utf8),
                  let object = try? JSONSerialization.jsonObject(with: data),
                  JSONSerialization.isValidJSONObject(object) else {
                throw FakeServerError.invalidRouteBody
            }
            return object
        }
    }
}
