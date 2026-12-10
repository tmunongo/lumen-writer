import Foundation

@main
struct CheckMain {
    @MainActor static func main() throws {
        try ManuscriptChecks.run()
        print("Manuscript checks passed")
    }
}
