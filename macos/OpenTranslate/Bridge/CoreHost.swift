import Foundation

@MainActor
final class CoreHost {
    let core: CoreObject
    let recorder: SettingsEventRecorder
    let events: CoreEventsSink

    init(core: CoreObject, events: CoreEventsSink, recorder: SettingsEventRecorder) {
        self.core = core
        self.events = events
        self.recorder = recorder
    }

    static func makeDefault() throws -> CoreHost {
        let dataDirectory = try resolvedDataDirectory()
        try FileManager.default.createDirectory(
            at: dataDirectory,
            withIntermediateDirectories: true
        )
        let recorder = SettingsEventRecorder()
        let events = CoreEventsSink(recorder: recorder)
        let core = try makeCoreObject(dataDirectory: dataDirectory, events: events)
        return CoreHost(core: core, events: events, recorder: recorder)
    }

    static func resolvedDataDirectory() throws -> URL {
        #if UITEST_VAULT
        return try DataDirectoryPolicy.dataDirectory(
            requiresOverride: true,
            environment: ProcessInfo.processInfo.environment
        )
        #else
        return try DataDirectoryPolicy.dataDirectory(
            requiresOverride: false,
            environment: ProcessInfo.processInfo.environment
        )
        #endif
    }

    private static func makeCoreObject(
        dataDirectory: URL,
        events: CoreEventsSink
    ) throws -> CoreObject {
        #if UITEST_VAULT
        return try CoreObject.newWithTestVault(dataDir: dataDirectory.path, events: events)
        #else
        return try CoreObject(dataDir: dataDirectory.path, events: events)
        #endif
    }
}
