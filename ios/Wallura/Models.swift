import AVFoundation
import Foundation

struct WalluraVideo: Identifiable, Codable, Hashable {
    var id: UUID
    var name: String
    var fileName: String
    var size: Int64
    var duration: Double
    var added: Date
    var favorite: Bool
}

enum SortOrder: String, CaseIterable, Identifiable {
    case newest = "Neueste"
    case oldest = "Älteste"
    case name = "Name"
    case size = "Größe"

    var id: String { rawValue }
}

/// Bibliothek der App: Videos liegen im Dokumente-Ordner, die Liste in library.json.
final class Library: ObservableObject {
    @Published private(set) var videos: [WalluraVideo] = []
    @Published var query = ""
    @Published var favoritesOnly = false
    @Published var sort: SortOrder = .newest
    @Published var status = "Bereit."

    static let documents: URL = {
        let base = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first
            ?? URL(fileURLWithPath: NSTemporaryDirectory(), isDirectory: true)
        try? FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
        return base
    }()

    private var indexURL: URL {
        Library.documents.appendingPathComponent("library.json")
    }

    init() {
        load()
    }

    func load() {
        guard
            let data = try? Data(contentsOf: indexURL),
            let list = try? JSONDecoder().decode([WalluraVideo].self, from: data)
        else { return }
        videos = list
    }

    private func save() {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted]
        if let data = try? encoder.encode(videos) {
            try? data.write(to: indexURL, options: .atomic)
        }
    }

    func url(for video: WalluraVideo) -> URL {
        Library.documents.appendingPathComponent(video.fileName)
    }

    func importVideos(from urls: [URL]) {
        guard !urls.isEmpty else { return }
        var added = 0

        for url in urls {
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }

            let base = url.deletingPathExtension().lastPathComponent
            let ext = url.pathExtension
            var target = Library.documents.appendingPathComponent(url.lastPathComponent)
            var counter = 2
            while FileManager.default.fileExists(atPath: target.path) {
                let suffix = ext.isEmpty ? "" : ".\(ext)"
                target = Library.documents.appendingPathComponent("\(base) \(counter)\(suffix)")
                counter += 1
            }

            do {
                try FileManager.default.copyItem(at: url, to: target)
            } catch {
                status = "Konnte \(url.lastPathComponent) nicht übernehmen."
                continue
            }

            let asset = AVURLAsset(url: target)
            let seconds = CMTimeGetSeconds(asset.duration)
            let attributes = try? FileManager.default.attributesOfItem(atPath: target.path)
            let size = (attributes?[.size] as? NSNumber)?.int64Value ?? 0

            videos.append(
                WalluraVideo(
                    id: UUID(),
                    name: target.deletingPathExtension().lastPathComponent,
                    fileName: target.lastPathComponent,
                    size: size,
                    duration: seconds.isFinite ? seconds : 0,
                    added: Date(),
                    favorite: false
                )
            )
            added += 1
        }

        if added > 0 {
            save()
            status = added == 1 ? "1 Video hinzugefügt." : "\(added) Videos hinzugefügt."
        }
    }

    func delete(_ video: WalluraVideo) {
        try? FileManager.default.removeItem(at: url(for: video))
        videos.removeAll { $0.id == video.id }
        save()
        status = "Video gelöscht."
    }

    func toggleFavorite(_ video: WalluraVideo) {
        guard let index = videos.firstIndex(where: { $0.id == video.id }) else { return }
        videos[index].favorite.toggle()
        save()
    }

    func clearAll() {
        for video in videos {
            try? FileManager.default.removeItem(at: url(for: video))
        }
        videos = []
        save()
        status = "Bibliothek geleert."
    }

    var totalSize: Int64 {
        videos.reduce(0) { $0 + $1.size }
    }

    var filtered: [WalluraVideo] {
        var list = videos
        if favoritesOnly {
            list = list.filter { $0.favorite }
        }
        let needle = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if !needle.isEmpty {
            list = list.filter { $0.name.lowercased().contains(needle) }
        }
        switch sort {
        case .newest:
            list.sort { $0.added > $1.added }
        case .oldest:
            list.sort { $0.added < $1.added }
        case .name:
            list.sort { $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending }
        case .size:
            list.sort { $0.size > $1.size }
        }
        return list
    }

    static func sizeText(_ bytes: Int64) -> String {
        let formatter = ByteCountFormatter()
        formatter.countStyle = .file
        formatter.allowedUnits = [.useKB, .useMB, .useGB]
        return formatter.string(fromByteCount: bytes)
    }

    static func timeText(_ seconds: Double) -> String {
        guard seconds.isFinite, seconds > 0 else { return "--:--" }
        let total = Int(seconds.rounded())
        return String(format: "%d:%02d", total / 60, total % 60)
    }
}
