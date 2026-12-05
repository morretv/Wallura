import SwiftUI
import UniformTypeIdentifiers

struct LibraryView: View {
    @EnvironmentObject private var library: Library
    @EnvironmentObject private var player: Player
    @StateObject private var thumbs = Thumbs()

    @State private var importing = false
    @State private var preview: WalluraVideo?
    @State private var pendingDelete: WalluraVideo?

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 10) {
                header
                searchField
                addButton
                activeCard
                filters
                sortChips
                list
            }
            .padding(.horizontal, 16)
            .padding(.top, 16)
            .padding(.bottom, 12)
        }
        .background(Theme.bg)
        .fileImporter(
            isPresented: $importing,
            allowedContentTypes: [.movie],
            allowsMultipleSelection: true
        ) { result in
            switch result {
            case .success(let urls):
                library.importVideos(from: urls)
            case .failure:
                library.status = "Auswahl abgebrochen."
            }
        }
        .fullScreenCover(item: $preview) { video in
            PlayerScreen(video: video)
        }
        .confirmationDialog(
            "Video löschen?",
            isPresented: Binding(
                get: { pendingDelete != nil },
                set: { if !$0 { pendingDelete = nil } }
            ),
            titleVisibility: .visible
        ) {
            Button("Löschen", role: .destructive) {
                if let video = pendingDelete {
                    if player.video?.id == video.id {
                        player.stop()
                    }
                    library.delete(video)
                }
                pendingDelete = nil
            }
            Button("Abbrechen", role: .cancel) {
                pendingDelete = nil
            }
        } message: {
            Text(pendingDelete?.name ?? "")
        }
    }

    private var countText: String {
        let count = library.filtered.count
        return count == 1 ? "1 Video" : "\(count) Videos"
    }

    private var header: some View {
        HStack(alignment: .bottom, spacing: 8) {
            Text("Bibliothek")
                .font(.system(size: 24, weight: .bold))
                .foregroundColor(Theme.text)
            Text(countText)
                .font(.system(size: 11))
                .foregroundColor(Theme.muted)
                .padding(.bottom, 3)
            Spacer(minLength: 0)
        }
    }

    private var searchField: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: 13))
                .foregroundColor(Theme.dim)
            TextField("Suchen", text: $library.query)
                .font(.system(size: 14))
                .foregroundColor(Theme.text)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
            if !library.query.isEmpty {
                Button {
                    library.query = ""
                } label: {
                    Image(systemName: "xmark.circle.fill")
                        .foregroundColor(Theme.dim)
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.horizontal, 14)
        .frame(height: 46)
        .background(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .fill(Theme.surface)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .stroke(Theme.border, lineWidth: 1)
        )
    }

    private var addButton: some View {
        Button {
            importing = true
        } label: {
            Text("＋ Video hinzufügen")
                .frame(maxWidth: .infinity)
        }
        .buttonStyle(PillStyle(kind: .primary))
    }

    private var activeCard: some View {
        Card {
            HStack(spacing: 10) {
                VStack(alignment: .leading, spacing: 3) {
                    Text("AKTUELLES VIDEO")
                        .font(.system(size: 9, weight: .bold))
                        .foregroundColor(Theme.muted)
                    Text(player.video?.name ?? "Nichts ausgewählt")
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundColor(Theme.text)
                        .lineLimit(1)
                }
                Spacer(minLength: 0)
                Button {
                    if let video = player.video {
                        preview = video
                    }
                } label: {
                    Text("Ansehen")
                }
                .buttonStyle(PillStyle(kind: .secondary))
                .disabled(player.video == nil)
                .opacity(player.video == nil ? 0.45 : 1)
            }
        }
    }

    private var filters: some View {
        HStack(spacing: 8) {
            chip("Alle", active: !library.favoritesOnly) {
                library.favoritesOnly = false
            }
            chip("★ Favoriten", active: library.favoritesOnly) {
                library.favoritesOnly = true
            }
            Spacer(minLength: 0)
        }
    }

    private var sortChips: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                ForEach(SortOrder.allCases) { order in
                    chip(order.rawValue, active: library.sort == order) {
                        library.sort = order
                    }
                }
            }
        }
    }

    private func chip(_ title: String, active: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(title)
        }
        .buttonStyle(PillStyle(kind: active ? .chipOn : .chipOff))
    }

    private var list: some View {
        LazyVStack(spacing: 8) {
            if library.filtered.isEmpty {
                emptyState
            } else {
                ForEach(library.filtered) { video in
                    row(video)
                }
            }
        }
        .padding(.top, 2)
    }

    private var emptyState: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(library.videos.isEmpty ? "Noch keine Videos" : "Nichts gefunden")
                .font(.system(size: 14, weight: .semibold))
                .foregroundColor(Theme.text)
            Text(
                library.videos.isEmpty
                    ? "Tippe auf „Video hinzufügen“ und wähle ein Video aus Dateien aus."
                    : "Ändere die Suche oder den Filter."
            )
            .font(.system(size: 12))
            .foregroundColor(Theme.muted)
            .fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(16)
        .background(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .fill(Theme.surface)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .stroke(Theme.border, lineWidth: 1)
        )
    }

    private func row(_ video: WalluraVideo) -> some View {
        HStack(spacing: 12) {
            thumbnail(video)

            VStack(alignment: .leading, spacing: 3) {
                Text(video.name)
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundColor(Theme.text)
                    .lineLimit(1)
                Text("\(Library.sizeText(video.size)) · \(Library.timeText(video.duration))")
                    .font(.system(size: 10))
                    .foregroundColor(Theme.muted)
                    .lineLimit(1)
            }

            Spacer(minLength: 0)

            Button {
                library.toggleFavorite(video)
            } label: {
                Image(systemName: video.favorite ? "star.fill" : "star")
                    .font(.system(size: 13))
                    .foregroundColor(video.favorite ? Theme.accent : Theme.dim)
                    .frame(width: 34, height: 34)
            }
            .buttonStyle(.plain)

            Button {
                preview = video
            } label: {
                Image(systemName: "play.fill")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundColor(Theme.onAccent)
                    .frame(width: 34, height: 34)
                    .background(
                        RoundedRectangle(cornerRadius: 10, style: .continuous)
                            .fill(Theme.accent)
                    )
            }
            .buttonStyle(.plain)
        }
        .padding(10)
        .background(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .fill(Theme.surface)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .stroke(Theme.border, lineWidth: 1)
        )
        .contextMenu {
            Button {
                preview = video
            } label: {
                Label("Abspielen", systemImage: "play.fill")
            }
            ShareLink(item: library.url(for: video)) {
                Label("Teilen", systemImage: "square.and.arrow.up")
            }
            Button(role: .destructive) {
                pendingDelete = video
            } label: {
                Label("Löschen", systemImage: "trash")
            }
        }
    }

    private func thumbnail(_ video: WalluraVideo) -> some View {
        ZStack {
            RoundedRectangle(cornerRadius: 10, style: .continuous)
                .fill(Theme.thumbBg)
            if let image = thumbs.image(for: video, url: library.url(for: video)) {
                Image(uiImage: image)
                    .resizable()
                    .aspectRatio(contentMode: .fill)
            } else {
                Image(systemName: "film")
                    .font(.system(size: 14))
                    .foregroundColor(Theme.dim)
            }
        }
        .frame(width: 64, height: 44)
        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
    }
}
