import XCTest
@testable import Lumen

final class ManuscriptTests: XCTestCase {
    @MainActor func testManuscriptWorkflow() throws {
        try ManuscriptChecks.run()
    }
}
