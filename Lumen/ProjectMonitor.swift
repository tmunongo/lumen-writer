import AppKit

final class ProjectMonitor: NSObject, NSFilePresenter, @unchecked Sendable {
    let presentedItemURL: URL?
    let presentedItemOperationQueue: OperationQueue
    let change: @Sendable (URL?) -> Void
    let moved: @Sendable (URL) -> Void

    init(root: URL, change: @escaping @Sendable (URL?) -> Void, moved: @escaping @Sendable (URL) -> Void) {
        presentedItemURL = root
        presentedItemOperationQueue = OperationQueue()
        presentedItemOperationQueue.maxConcurrentOperationCount = 1
        self.change = change
        self.moved = moved
        super.init()
        NSFileCoordinator.addFilePresenter(self)
    }

    func stop() { NSFileCoordinator.removeFilePresenter(self) }
    func presentedItemDidChange() { change(nil) }
    func presentedItemDidMove(to newURL: URL) { moved(newURL) }
    func presentedSubitemDidAppear(at url: URL) { change(url) }
    func presentedSubitemDidChange(at url: URL) { change(url) }
    func presentedSubitem(at oldURL: URL, didMoveTo newURL: URL) { change(newURL); change(oldURL) }
    func presentedSubitem(at url: URL, didGain version: NSFileVersion) { change(url) }
}

extension Workspace {
    func watch() {
        guard let files else { return }
        let root = files.root
        monitor = ProjectMonitor(root: root) { [weak self] url in
            Task { @MainActor in
                guard let self, self.files?.root == root else { return }
                self.queueRefresh(url)
            }
        } moved: { [weak self] url in
            Task { @MainActor in
                guard let self, self.files?.root == root else { return }
                self.files = ProjectFiles(root: url, recoveryRoot: files.recoveryRoot)
                self.monitor?.stop()
                self.watch()
                if let bookmark = self.bookmark() { UserDefaults.standard.set(bookmark, forKey: "lastFolder") }
                self.queueRefresh(nil)
            }
        }
        updateTransferStatus()
        queueRefresh(nil)
    }

    func queueRefresh(_ url: URL?) {
        if let url { changedFiles.insert(url) }
        refreshTask?.cancel()
        refreshTask = Task { [weak self] in
            do { try await Task.sleep(for: .milliseconds(240)) } catch { return }
            guard let self else { return }
            let changes = self.changedFiles
            self.changedFiles.removeAll()
            self.attempt { try self.refresh(changes) }
        }
    }

    func refresh(_ changed: Set<URL> = []) throws {
        guard let files, let existing = book else { return }
        var candidates = changed
        candidates.insert(files.manifest)
        if changed.isEmpty { candidates.insert(files.revisionFile) }
        if outlining && changed.isEmpty { candidates.insert(files.outlineFile) }
        if let sheet { candidates.insert(files.sheet(sheet)) }
        if let chapter { candidates.insert(files.note(chapter.id)) }
        for url in candidates { try archiveConflicts(at: url, files: files) }
        if changed.isEmpty || changed.contains(files.revisionFile) {
            attempt {
                let latest = try files.readRevisionNotes().0
                if latest != revisionNotes { revisionNotes = latest }
                if let editingNote, latest.first(where: { $0.id == editingNote.id }) != editingNote {
                    self.editingNote = latest.first { $0.id == editingNote.id }
                }
            }
        }
        if outlining && (changed.isEmpty || changed.contains(files.outlineFile)) {
            attempt {
                let notes = try files.readOutline().notes
                if notes != outlineNotes { outlineNotes = notes }
            }
        }
        let (next, bytes) = try files.load()
        guard next.id == existing.id else { throw CheckInput("The folder now contains a different manuscript. Reopen it to continue.") }
        let current = sheet
        let target = next.chapters.flatMap(\.sheets).first { $0.id == current?.id }
        if dirty && target?.file != current?.file, let current {
            try files.recover(Data(text.utf8), named: files.sheet(current).lastPathComponent)
            dirty = false
            message = "The sheet moved or changed elsewhere. Your draft is in Open Recovery Folder."
        }
        let structureChanged = manifestBytes != bytes
        if structureChanged { manifestBytes = bytes; book = next }
        let otherDraftChanged = changed.contains { url in
            url.deletingLastPathComponent().lastPathComponent == "Sheets" && url != target.map(files.sheet)
        }
        if structureChanged || changed.isEmpty || otherDraftChanged {
            countOtherSheets(invalidating: changed, reload: changed.isEmpty)
        }
        if let target, let current, target.file == current.file {
            do {
                let latest = try files.readText(target)
                if latest != baseline && dirty { try flush() }
                if latest != baseline || !editable {
                    baseline = latest; text = latest; editable = true; countWords()
                }
            } catch ManuscriptError.unavailable {
                if !dirty { editable = false }
                cloudStatus = "Waiting for download"
                return
            } catch {
                if !dirty { editable = false }
                throw error
            }
        } else {
            select(target?.id ?? next.chapters[0].sheets[0].id)
        }
        if let chapter, changed.contains(files.note(chapter.id)) { noteRevision += 1 }
        if !search.isEmpty && (structureChanged || changed.contains(where: { $0.deletingLastPathComponent().lastPathComponent == "Sheets" })) { runSearch() }
        updateTransferStatus()
    }

    private func archiveConflicts(at url: URL, files: ProjectFiles) throws {
        guard let versions = NSFileVersion.unresolvedConflictVersionsOfItem(at: url), !versions.isEmpty else { return }
        if let current = try files.read(url) {
            try files.recover(current, named: "current-" + url.lastPathComponent)
        }
        for version in versions {
            let bytes = try Data(contentsOf: version.url)
            try files.recover(bytes, named: "alternative-" + url.lastPathComponent)
        }
        // A version is resolved only after every alternative has a durable local copy.
        for version in versions { version.isResolved = true }
        message = "iCloud delivered conflicting versions of \(url.lastPathComponent). Both versions are in Open Recovery Folder. The current file is open."
    }

    func updateTransferStatus() {
        guard let files, let sheet else { return }
        let url = files.sheet(sheet)
        let info = try? url.resourceValues(forKeys: [.isUbiquitousItemKey, .ubiquitousItemUploadingErrorKey, .ubiquitousItemDownloadingErrorKey, .ubiquitousItemIsUploadingKey, .ubiquitousItemIsUploadedKey, .ubiquitousItemDownloadingStatusKey])
        if info?.isUbiquitousItem == true {
            if let error = info?.ubiquitousItemUploadingError ?? info?.ubiquitousItemDownloadingError { cloudStatus = error.localizedDescription }
            else if info?.ubiquitousItemDownloadingStatus == .notDownloaded { cloudStatus = "Waiting for download" }
            else if info?.ubiquitousItemIsUploading == true { cloudStatus = "Uploading to iCloud" }
            else if info?.ubiquitousItemIsUploaded == true { cloudStatus = "In iCloud" }
            else { cloudStatus = "Saved on this Mac · Waiting for iCloud" }
        } else { cloudStatus = editable ? "Saved on this Mac" : "File unavailable" }
    }

    func openRecovery() {
        attempt {
            let folder = recoveryRoot
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            NSWorkspace.shared.open(folder)
        }
    }
}
