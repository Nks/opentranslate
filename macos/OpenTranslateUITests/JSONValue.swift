import Foundation

indirect enum JSONValue: Decodable, Encodable, Equatable {
    case string(String)
    case number(Double)
    case int(Int)
    case bool(Bool)
    case null
    case array([JSONValue])
    case object([String: JSONValue])

    init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        if container.decodeNil() {
            self = .null
        } else if let flag = try? container.decode(Bool.self) {
            self = .bool(flag)
        } else if let number = try? container.decode(Double.self) {
            self = .number(number)
        } else if let text = try? container.decode(String.self) {
            self = .string(text)
        } else if let entries = try? container.decode([JSONValue].self) {
            self = .array(entries)
        } else if let record = try? container.decode([String: JSONValue].self) {
            self = .object(record)
        } else {
            throw DecodingError.dataCorruptedError(
                in: container,
                debugDescription: "value is not JSON"
            )
        }
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        switch self {
        case .string(let text):
            try container.encode(text)
        case .number(let number):
            try container.encode(number)
        case .int(let value):
            try container.encode(value)
        case .bool(let flag):
            try container.encode(flag)
        case .null:
            try container.encodeNil()
        case .array(let entries):
            try container.encode(entries)
        case .object(let record):
            try container.encode(record)
        }
    }

    var string: String? {
        if case .string(let text) = self {
            return text
        }
        return nil
    }

    var bool: Bool? {
        if case .bool(let flag) = self {
            return flag
        }
        return nil
    }

    var number: Double? {
        if case .number(let value) = self {
            return value
        }
        return nil
    }

    var object: [String: JSONValue]? {
        if case .object(let record) = self {
            return record
        }
        return nil
    }

    var array: [JSONValue]? {
        if case .array(let entries) = self {
            return entries
        }
        return nil
    }

    var jsonText: String {
        let data = (try? JSONEncoder().encode(self)) ?? Data("null".utf8)
        return String(decoding: data, as: UTF8.self)
    }

    func dottedValue(segments: [String]) -> String? {
        var current: JSONValue = self
        for segment in segments {
            guard let record = current.object, let next = record[segment] else {
                return nil
            }
            current = next
        }
        return current.string
    }

    static func load(data: Data) throws -> JSONValue {
        try JSONDecoder().decode(JSONValue.self, from: data)
    }

    static func pretty(_ value: JSONValue) -> String {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        let data = (try? encoder.encode(value)) ?? Data("[]".utf8)
        return String(decoding: data, as: UTF8.self) + "\n"
    }
}
