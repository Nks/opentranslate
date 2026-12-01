import Foundation

@MainActor
final class CoreHost {
    static var productionConstructorCallCount = 0

    let core: CoreObject
    let recorder: SettingsEventRecorder
    private let events: CoreEventsSink

    init(core: CoreObject, events: CoreEventsSink, recorder: SettingsEventRecorder) {
        self.core = core
        self.events = events
        self.recorder = recorder
    }

    static func makeProduction(dataDirectory: URL = productionDataDirectory) throws -> CoreHost {
        productionConstructorCallCount += 1
        try FileManager.default.createDirectory(
            at: dataDirectory,
            withIntermediateDirectories: true
        )
        let recorder = SettingsEventRecorder()
        let events = CoreEventsSink(recorder: recorder)
        let core = try CoreObject(dataDir: dataDirectory.path, events: events)
        return CoreHost(core: core, events: events, recorder: recorder)
    }

    static var productionDataDirectory: URL {
        if let override = ProcessInfo.processInfo.environment["OPENTRANSLATE_DATA_DIR"],
           !override.isEmpty {
            return URL(fileURLWithPath: override, isDirectory: true)
        }
        let applicationSupport = FileManager.default.urls(
            for: .applicationSupportDirectory,
            in: .userDomainMask
        ).first ?? URL(fileURLWithPath: NSHomeDirectory())
            .appendingPathComponent("Library/Application Support")
        return applicationSupport.appendingPathComponent("opentranslate-desktop", isDirectory: true)
    }
}
