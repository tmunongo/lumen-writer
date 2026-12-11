import SwiftUI
import ImageIO
import UniformTypeIdentifiers

enum LibraryIcon: Hashable, Codable {
    case symbol(String)
    case image(Data)

    static func importing(_ url: URL) throws -> Self {
        let access = url.startAccessingSecurityScopedResource()
        defer { if access { url.stopAccessingSecurityScopedResource() } }
        let options: [CFString: Any] = [kCGImageSourceCreateThumbnailFromImageAlways: true,
                                        kCGImageSourceCreateThumbnailWithTransform: true,
                                        kCGImageSourceThumbnailMaxPixelSize: 64]
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
              let thumbnail = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary),
              let data = NSBitmapImageRep(cgImage: thumbnail).representation(using: .png, properties: [:])
        else { throw CheckInput("Choose a readable image for this icon.") }
        return .image(data)
    }
}

extension Workspace {
    func setIcon(_ icon: LibraryIcon?, replacing original: LibraryIcon?, project: UUID, sheet: UUID?) throws {
        try changeBook { book, _ in
            guard book.id == project else { throw ManuscriptError.invalid }
            let changed = CheckInput("The icon changed elsewhere. Open the menu again to see the current icon.")
            if let sheet {
                try book.updateSheet(sheet) { item in
                    guard item.icon == original else { throw changed }
                    item.icon = icon
                }
            } else {
                guard book.icon == original else { throw changed }
                book.icon = icon
            }
        }
    }
}

struct LibraryIconView: View, Equatable {
    let icon: LibraryIcon?
    let fallback: String
    var size: CGFloat = 16

    var body: some View {
        Group {
            if case .image(let data) = icon, let image = NSImage(data: data) {
                Image(nsImage: image).resizable().scaledToFit()
            } else if case .symbol(let name) = icon {
                Image(systemName: name)
            } else {
                Image(systemName: fallback)
            }
        }.frame(width: size, height: size).accessibilityHidden(true)
    }
}

struct IconChoices: View {
    let model: Workspace
    let project: UUID
    let sheet: Sheet?
    let original: LibraryIcon?
    private static let symbols = [
        ("Book", "book.closed"), ("Page", "doc.text"), ("Bookmark", "bookmark"),
        ("Pen", "pencil"), ("Star", "star"), ("Leaf", "leaf"),
        ("Compass", "safari"), ("Wave", "water.waves"), ("Idea", "lightbulb"),
        ("Camera", "camera"), ("Microphone", "mic"), ("Flag", "flag")
    ]

    var body: some View {
        ForEach(Self.symbols, id: \.1) { title, name in
            Button { save(.symbol(name)) } label: { Label(title, systemImage: name) }
        }
        Divider()
        Button("Choose Image…") {
            let panel = NSOpenPanel()
            panel.allowedContentTypes = [.image]
            panel.canChooseDirectories = false
            if panel.runModal() == .OK, let url = panel.url {
                model.attempt { save(try LibraryIcon.importing(url)) }
            }
        }
        Button("Use Default Icon") { save(nil) }.disabled(original == nil)
    }

    private func save(_ icon: LibraryIcon?) {
        model.attempt { try model.setIcon(icon, replacing: original, project: project, sheet: sheet?.id) }
    }
}
