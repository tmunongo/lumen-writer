import Foundation
import PDFKit
#if !LUMEN_CHECK
@testable import Lumen
#endif

struct CheckFailure: Error, CustomStringConvertible {
    let description: String
    init(_ description: String) { self.description = description }
}

enum ManuscriptChecks {
    static func expect(_ value: @autoclosure () throws -> Bool, _ detail: String) throws {
        guard try value() else { throw CheckFailure(detail) }
    }

    @MainActor static func run() throws {
        let prose = "It really really was simple. " + Array(repeating: "another word", count: 19).joined(separator: " ") + "."
        let findings = Revision.examine(prose)
        try expect(findings.contains { $0.kind == .adverb } && findings.contains { $0.kind == .repeated } && findings.contains { $0.kind == .sentence }, "All local revision categories")
        try expect(findings.allSatisfy { (prose as NSString).substring(with: $0.range) == $0.passage }, "Revision ranges match the text")
        let citation = Source().marker(number: 3)
        let quoted = "> 🌊 " + prose + "\r\n> This is really really verbatim.\r\n\r\n"
        let cited = String(repeating: "tide ", count: 30) + citation + "turns."
        let draft = quoted + cited + "\n\nIt really matters. We really counted."
        let observations = Revision.examine(draft)
        try expect(observations.allSatisfy { $0.range.location >= quoted.utf16.count }, "Revision skips quoted prose")
        try expect(!observations.contains { $0.kind == .sentence }, "Citation IDs contribute no words to a near-threshold sentence")
        let longCited = Revision.examine(cited.replacingOccurrences(of: "turns.", with: "turns again."))
        try expect(longCited.first { $0.kind == .sentence }?.passage.hasSuffix("tide turns again.") == true, "A long sentence preview shows prose around the citation")
        let adverbs = observations.filter { $0.kind == .adverb }
        try expect(adverbs.count == 2 && adverbs.allSatisfy { (draft as NSString).substring(with: $0.range) == "really" }, "Filtered findings keep native selection offsets after quotations, citations and emoji")
        let first = adverbs[0], last = adverbs[1]
        try expect(Revision.adjacent(in: adverbs, selection: first.range, current: first.id, forward: false)?.id == last.id, "Previous wraps within the category")
        let edited = (draft as NSString).replacingCharacters(in: first.range, with: "still")
        let updated = Revision.examine(edited).filter { $0.kind == .adverb }
        let afterEdit = NSRange(location: first.range.location + "still".utf16.count, length: 0)
        let remaining = (edited as NSString).range(of: "really", options: .backwards)
        try expect(Revision.adjacent(in: updated, selection: afterEdit, current: first.id, forward: true)?.range == remaining, "Next follows the shifted finding after an edit")
        let root = FileManager.default.temporaryDirectory.appending(path: "Lumen Checks \(UUID())")
        defer { try? FileManager.default.removeItem(at: root) }
        let recovery = FileManager.default.temporaryDirectory.appending(path: "Lumen Recovery Check " + UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: recovery) }
        let model = Workspace(recoveryRoot: recovery)
        try model.openProject(root, create: true, recordRecent: false)
        let disk = ProjectFiles(root: root)
        let project = try disk.load().0
        do {
            let marker = root.appending(path: ".lumen-desktop")
            try Data(project.id.uuidString.utf8).write(to: marker)
            defer { try? FileManager.default.removeItem(at: marker) }
            let lock = try FileHandle(forUpdating: marker)
            defer { try? lock.close() }
            try expect(flock(lock.fileDescriptor, LOCK_EX | LOCK_NB) == 0, "Acquire desktop lock")
            let sheet = disk.sheet(project.chapters[0].sheets[0])
            do {
                try disk.write(Data("blocked".utf8), to: sheet, replacing: Data())
                throw CheckFailure("A desktop write must block Swift replacement")
            } catch ManuscriptError.busy {}
            try expect(try disk.read(sheet) == Data(), "Locked draft unchanged")
        }
        let sheetID = project.chapters[0].sheets[0].id
        let imageURL = root.appending(path: "Icon.png")
        let pixel = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 96, pixelsHigh: 96,
                                     bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                                     colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        try pixel.representation(using: .png, properties: [:])!.write(to: imageURL)
        let imageIcon = try LibraryIcon.importing(imageURL)
        try model.setIcon(.symbol("leaf"), replacing: nil, project: project.id, sheet: nil)
        try model.setIcon(imageIcon, replacing: nil, project: project.id, sheet: sheetID)
        try FileManager.default.removeItem(at: imageURL)
        let decorated = try disk.load().0
        try expect(decorated.icon == .symbol("leaf") && decorated.chapters[0].sheets[0].icon == imageIcon, "Project and sheet icons persist independently of the imported image")
        try model.setIcon(nil, replacing: imageIcon, project: project.id, sheet: sheetID)
        try expect(try disk.load().0.chapters[0].sheets[0].icon == nil, "A sheet can return to its default icon")
        try expect(project.writingGoal == nil, "A project without a saved goal opens normally")
        let goal = WritingGoal(amount: 60_000, deadline: DateComponents(year: 2027, month: 3, day: 15))
        try model.setWritingGoal(goal, replacing: nil, project: project.id)
        try expect(try disk.load().0.writingGoal == goal, "Word target and calendar deadline persist together")
        let legacyGoal = try JSONDecoder().decode(WritingGoal.self, from: Data(#"{"words":900}"#.utf8))
        try expect(legacyGoal == WritingGoal(amount: 900), "Existing word goals keep their original unit")
        let characters = WritingGoal(amount: 20, unit: .characters)
        try model.setWritingGoal(characters, replacing: nil, project: project.id, sheet: sheetID)
        let withSheetGoal = try disk.load().0
        try expect(withSheetGoal.chapters[0].sheets[0].writingGoal == characters && withSheetGoal.writingGoal == goal, "A sheet character goal reopens independently of its project word goal")
        for target in [characters, WritingGoal(amount: 20)] {
            try expect([19, 20, 21, 20, 19].map(target.status) == [.below, .met, .over, .met, .below], "The tracker distinguishes the exact target in both directions")
        }
        let counts = SheetCounts("# **e\u{301}** 👨‍👩‍👧‍👦\nA" + Source().marker(number: 1))
        try expect(counts.characters == 5, "Character goals include spaces and line breaks and exclude formatting and citation IDs")
        let blocks = SheetCounts("One line\r\ncontinues.\r\n \r\n\r\nAnother paragraph.\n")
        try expect(blocks.paragraphs == 2 && SheetCounts(" \n\n").paragraphs == 0, "Blank lines separate paragraphs and a hard line break can continue one")
        try expect(blocks.lines == 5 && SheetCounts("").lines == 0 && SheetCounts("last line").lines == 1,
                   "Line goals count blank lines and unterminated lines, treating CRLF as one break")
        let halfPage = SheetCounts(String(repeating: "word ", count: 125))
        let fullPage = halfPage + halfPage
        try expect(SheetCounts.zero[.pages] == 0 && halfPage[.pages] == 1 && fullPage[.pages] == 1 &&
                   (fullPage + SheetCounts("one"))[.pages] == 2, "Project pages round once after adding the words from each sheet")
        try expect(fullPage[.readingTime, .book] == 60 && fullPage[.readingTime, .blogPost] == 60 &&
                   fullPage[.readingTime, .youtubeScript] == 100, "Reading and narration use their displayed rates")
        let oneWord = SheetCounts("word")
        try expect((oneWord + oneWord)[.readingTime, .youtubeScript] == 1, "Project duration rounds after combining beats")
        try expect(ReadingTime.target(from: " 5:30 ") == 330 && ReadingTime.target(from: "5") == 300 &&
                   ReadingTime.target(from: "0:01") == 1 && ReadingTime.clock(3_605) == "60:05", "Duration input accepts minutes and m:ss")
        for invalid in ["0", "0:00", "2:60", "-1", ":30", "2:", "1:02:03", "3.5", "\(Int.max):59"] {
            try expect(ReadingTime.target(from: invalid) == nil, "Invalid or overflowing durations cannot be saved")
        }
        try expect(SheetCounts("Dr. Lee waited. Did she leave? Yes!").sentences == 3 &&
                   SheetCounts("潮が満ちた。雨が降った。").sentences == 2 && SheetCounts(" \n\n").sentences == 0,
                   "Sentence goals recognize abbreviations, Unicode punctuation and empty lines")
        for unit in GoalUnit.allCases {
            let updated = WritingGoal(amount: 10_000, unit: unit, deadline: goal.deadline)
            try model.setWritingGoal(updated, replacing: goal, project: project.id)
            try expect(try disk.load().0.writingGoal == updated, "Each project goal measure and its deadline survive reopening")
            try model.setWritingGoal(goal, replacing: updated, project: project.id)
        }
        do {
            try model.setWritingGoal(nil, replacing: nil, project: project.id, sheet: sheetID)
            throw CheckFailure("A stale sheet editor removed a newer goal")
        } catch is CheckInput { }
        try model.setWritingGoal(nil, replacing: characters, project: project.id, sheet: sheetID)
        try expect(try disk.load().0.chapters[0].sheets[0].writingGoal == nil, "Removing a sheet goal restores its count")
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "America/New_York")!
        for (day, expected) in [(13, 2), (15, 0), (16, -1)] {
            let date = calendar.date(from: DateComponents(year: 2027, month: 3, day: day, hour: 23))!
            try expect(goal.daysLeft(on: date, calendar: calendar) == expected, "Deadline counts local days across daylight saving, including today and overdue")
        }
        let english = Locale(identifier: "en_US")
        try expect(WritingGoal.target(from: "60,000", locale: english) == 60_000, "The goal editor accepts grouped word counts")
        for invalid in ["0", "-5", "2.5", "20,00", "two", "9999999999999999999999"] {
            try expect(WritingGoal.target(from: invalid, locale: english) == nil, "Invalid targets cannot be saved")
        }
        let undated = WritingGoal(amount: 800, deadline: nil)
        try model.setWritingGoal(undated, replacing: goal, project: project.id)
        do {
            try model.setWritingGoal(nil, replacing: goal, project: project.id)
            throw CheckFailure("A stale goal editor removed a newer target")
        } catch is CheckInput { }
        try expect(try disk.load().0.writingGoal == undated, "Editing a goal can remove just the deadline")
        try model.setWritingGoal(nil, replacing: undated, project: project.id)
        try expect(try disk.load().0.writingGoal == nil, "Removing a goal restores the ordinary word count")
        let original = try disk.load().0.chapters[0].sheets[0]
        model.edit("First passage.\nSecond passage.")
        model.caret = NSRange(location: 15, length: 0)
        try model.split(title: "Second sheet")
        try expect(model.text == "Second passage.", "Split must select the complete second passage")
        try expect(model.chapter?.sheets.first?.id == original.id, "Split must preserve the first sheet identity")
        try model.reorder(model.selected!, by: -1)
        let stored = try disk.load().0
        try expect(try disk.readText(stored.chapters[0].sheets[0]) == "Second passage.", "Reordered sheet text")
        try expect(try disk.readText(stored.chapters[0].sheets[1]) == "First passage.\n", "Original passage preserved")
        var source = Source()
        source.title = "Field Journal"; source.author = "A. Writer"; source.locator = "p. 12"
        source.excerpt = "An exact excerpt."
        try model.keep(source, takeaway: "Why it matters here.")
        let firstChapter = model.chapter!.id
        try model.add(chapter: true, title: "Chapter Two")
        try model.keep(model.sources[0], takeaway: "A different reason.")
        try expect(model.sources.count == 1 && model.sources[0].uses.count == 2, "One source can serve two chapters")
        try expect(model.sources[0].uses.first(where: { $0.chapter == firstChapter })?.takeaway == "Why it matters here.", "Private takeaway preserved")
        try expect(Source.id(at: 4, in: source.marker) == source.id, "Citation returns to exact source")
        model.edit("Evidence " + source.marker + " supports this. " + source.marker + "\n" + String(repeating: "This is a reading paragraph.\n", count: 140))
        try model.flush()
        try disk.write(Data("Private chapter notes".utf8), to: disk.note(model.chapter!.id), replacing: nil)
        try expect(try model.chapterNote().0 == "Private chapter notes", "Chapter notes can be reopened")
        let compiled = try CompiledManuscript(book: disk.load().0, files: disk, chapterID: nil)
        try expect(compiled.markdown.contains("[^lumen-1]: A. Writer, Field Journal, p. 12"), "Portable footnote definition")
        try expect(!compiled.markdown.contains("Private chapter notes") && !compiled.markdown.contains("different reason") && !compiled.markdown.contains(source.marker), "Research stays private")
        let document = PDFDocument(data: try compiled.pdf(title: "Manuscript"))
        try expect((document?.pageCount ?? 0) > 1 && document?.string?.contains("Source notes") == true, "PDF paginated and notes included")
        try expect(try disk.load().0.chapters.count == 2, "New chapter persisted")
        let activeURL = disk.sheet(model.sheet!)
        let previous = try disk.read(activeURL)
        try disk.write(Data("Remote draft".utf8), to: activeURL, replacing: previous)
        model.edit("Offline local draft")
        do { try model.flush(); throw CheckFailure("Concurrent save must report conflict") }
        catch ManuscriptError.changed { }
        let recovered = recovery.appending(path: root.lastPathComponent)
        let copies = try FileManager.default.contentsOfDirectory(at: recovered, includingPropertiesForKeys: nil)
        try expect(try copies.contains { try Data(contentsOf: $0) == Data("Offline local draft".utf8) }, "Local conflict version retained")
        try expect(try disk.read(activeURL) == Data("Remote draft".utf8), "Concurrent text never overwritten")
        try model.refresh()
        try expect(model.text == "Remote draft" && model.editable, "Reload current disk version")
        let imported = root.appending(path: "Imported chapter.md")
        let importedText = "# From Obsidian\n\nA standalone UTF-8 draft. 🖋"
        try Data(importedText.utf8).write(to: imported)
        try model.importDrafts(from: [imported])
        try expect(model.text == importedText && model.sheet?.title == "Imported chapter", "Markdown import preserves contents and title")
        try expect(try String(contentsOf: imported, encoding: .utf8) == importedText, "Import keeps the original file intact")
        try expect(disk.sheet(model.sheet!).lastPathComponent.hasPrefix("Imported chapter - "), "Finder filenames identify imported sheets")
        let second = FileManager.default.temporaryDirectory.appending(path: "Another Lumen Check " + UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: second) }
        model.caret = NSRange(location: 9, length: 0)
        try model.openProject(second, create: true, recordRecent: false)
        try model.openProject(root, recordRecent: false)
        try expect(model.text == importedText && model.caret.location == 9, "Reopening restores sheet and caret")
        let newDisk = ProjectFiles(root: root, recoveryRoot: recovery)
        let (originalBook, oldManifest) = try newDisk.load()
        var theirs = originalBook; theirs.chapters.reverse()
        try newDisk.save(theirs, replacing: oldManifest)
        var ours = originalBook; ours.title = "Local title"
        do { try newDisk.save(ours, replacing: oldManifest); throw CheckFailure("Concurrent structure must report conflict") }
        catch ManuscriptError.changed { }
        try model.refresh()
        try expect(model.book?.chapters.first?.id == theirs.chapters.first?.id, "Concurrent chapter order survives")

    }
}
