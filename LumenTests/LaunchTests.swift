import XCTest
@testable import Lumen

final class ManuscriptTests: XCTestCase {
    @MainActor func testReadThrough() throws { try ReadThroughChecks.run() }

    @MainActor func testNativeEditor() throws { try NativeEditorChecks.run() }

    @MainActor func testManuscriptWorkflow() throws {
        try ManuscriptChecks.run()
    }
}
