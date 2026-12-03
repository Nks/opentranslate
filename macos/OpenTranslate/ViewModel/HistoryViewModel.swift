import Foundation
import Observation

@MainActor
@Observable
final class HistoryViewModel {
    private(set) var entries: [HistoryEntry] = []
    private(set) var loading = false
    private(set) var error: String?

    var searchQuery = ""

    let core: CoreObjectProtocol
    let reopen: @MainActor (HistoryEntry) -> Void
    var searchNanoseconds: UInt64 = 300_000_000
    var scheduleID = 0
    var scheduledTask: Task<Void, Never>?

    init(
        core: CoreObjectProtocol,
        reopen: @escaping @MainActor (HistoryEntry) -> Void
    ) {
        self.core = core
        self.reopen = reopen
    }

    var hasEntries: Bool { !entries.isEmpty }
    var trimmedSearchQuery: String {
        searchQuery.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    func loadEntries() async {
        loading = true
        error = nil
        defer {
            loading = false
        }
        do {
            if trimmedSearchQuery.isEmpty {
                entries = try await core.historyList(
                    request: HistoryListRequest(limit: nil, offset: nil)
                )
            } else {
                entries = try await core.historySearch(
                    request: HistorySearchRequest(query: searchQuery, limit: nil)
                )
            }
        } catch let failure {
            error = errorParts(of: failure).message
        }
    }

    func onSearchInput(_ query: String) {
        searchQuery = query
        scheduleReload()
    }

    func deleteEntry(id: String) async {
        do {
            try await core.historyDelete(request: HistoryDeleteRequest(id: id))
            entries.removeAll { entry in entry.id == id }
        } catch let failure {
            error = errorParts(of: failure).message
        }
    }

    func clearAll() async {
        do {
            try await core.historyClear()
            entries = []
        } catch let failure {
            error = errorParts(of: failure).message
        }
    }

    func reopenEntry(_ entry: HistoryEntry) {
        reopen(entry)
    }

    func scheduleReload() {
        cancelSchedule()
        let id = scheduleID
        let nanoseconds = searchNanoseconds
        scheduledTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: nanoseconds)
            if Task.isCancelled {
                return
            }
            guard let self else {
                return
            }
            if self.scheduleID != id {
                return
            }
            await self.loadEntries()
        }
    }

    func cancelSchedule() {
        scheduleID += 1
        scheduledTask?.cancel()
        scheduledTask = nil
    }
}
