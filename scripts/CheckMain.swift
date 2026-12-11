import Foundation

@main
struct CheckMain {
    @MainActor static func main() {
        do {
            try ManuscriptChecks.run()
            try OutlineChecks.run()
            try ShortFormChecks.run()
            try NativeEditorChecks.run()
            try ReadThroughChecks.run()
            print("Manuscript checks passed")
        } catch {
            FileHandle.standardError.write(Data("Check failed: \(error)\n".utf8))
            exit(EXIT_FAILURE)
        }
    }
}
