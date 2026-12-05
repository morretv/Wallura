import SwiftUI

struct RootView: View {
    enum Page: String {
        case library = "Bibliothek"
        case settings = "Einstellungen"
    }

    @State private var page: Page = .library

    var body: some View {
        ZStack(alignment: .bottom) {
            Theme.bg.ignoresSafeArea()

            Group {
                if page == .library {
                    LibraryView()
                } else {
                    SettingsView()
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)

            DockBar(page: $page)
        }
        .preferredColorScheme(.dark)
    }
}

/// Untere Leiste wie auf dem Handy: Status, aktuelles Video, Steuerung, Seitenwahl.
struct DockBar: View {
    @EnvironmentObject private var library: Library
    @EnvironmentObject private var player: Player
    @Binding var page: RootView.Page

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(library.status)
                .font(.system(size: 10))
                .foregroundColor(Theme.muted)
                .lineLimit(2)
                .frame(maxWidth: .infinity, alignment: .leading)

            HStack(spacing: 10) {
                RoundedRectangle(cornerRadius: 8, style: .continuous)
                    .fill(Theme.thumbBg)
                    .frame(width: 40, height: 40)
                    .overlay(
                        Image(systemName: "play.rectangle")
                            .font(.system(size: 14))
                            .foregroundColor(Theme.dim)
                    )

                VStack(alignment: .leading, spacing: 2) {
                    Text(player.video?.name ?? "Wallura")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundColor(Theme.text)
                        .lineLimit(1)
                    Text(player.video == nil ? "Video-Bibliothek" : "Vorschau")
                        .font(.system(size: 9))
                        .foregroundColor(Theme.muted)
                        .lineLimit(1)
                }

                Spacer(minLength: 0)

                dockButton(player.isPlaying ? "pause.fill" : "play.fill") {
                    player.toggle()
                }
                dockButton("forward.end.fill") {
                    player.playNext(in: library.filtered, url: { library.url(for: $0) })
                }
                dockButton("stop.fill") {
                    player.stop()
                }
            }

            HStack(spacing: 6) {
                navButton("Bibliothek", .library)
                navButton("Einstellungen", .settings)
            }
        }
        .padding(12)
        .background(
            RoundedRectangle(cornerRadius: 20, style: .continuous)
                .fill(Theme.surface)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 20, style: .continuous)
                .stroke(Theme.border, lineWidth: 1)
        )
        .padding(.horizontal, 12)
        .padding(.bottom, 8)
    }

    private func dockButton(_ icon: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: icon)
                .font(.system(size: 12, weight: .semibold))
                .foregroundColor(Theme.text)
                .frame(width: 34, height: 34)
                .background(
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .fill(Theme.surface2)
                )
        }
        .buttonStyle(.plain)
    }

    private func navButton(_ title: String, _ target: RootView.Page) -> some View {
        Button {
            page = target
        } label: {
            Text(title)
                .font(.system(size: 12, weight: page == target ? .semibold : .regular))
                .foregroundColor(page == target ? Theme.onAccent : Theme.muted)
                .frame(maxWidth: .infinity, minHeight: 36)
                .background(
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .fill(page == target ? Theme.accent : Theme.surface2)
                )
        }
        .buttonStyle(.plain)
    }
}
