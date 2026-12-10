import XCTest
@testable import Lumen

final class LaunchTests: XCTestCase {
    func testWorkspaceCanBeCreated() {
        _ = WorkspaceView()
    }
}
