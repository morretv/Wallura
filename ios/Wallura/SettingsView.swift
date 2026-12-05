import SwiftUI

struct SettingsView: View {
    @EnvironmentObject private var library: Library
    @Environment(\.openURL) private var openURL

    @State private var confirmClear = false

    private var version: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "4.2.2"
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 8) {
                Text("Einstellungen")
                    .font(.system(size: 24, weight: .bold))
                    .foregroundColor(Theme.text)
                    .padding(.bottom, 4)

                section("Allgemein") {
                    infoRow("Videos", "\(library.videos.count)")
                    infoRow("Belegt", Library.sizeText(library.totalSize))
                    note("Videos liegen im Ordner der App und sind über die Dateien-App sichtbar („Auf meinem iPhone“ → „Wallura“).")
                    Button {
                        confirmClear = true
                    } label: {
                        Text("Bibliothek leeren")
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(PillStyle(kind: .danger))
                    .disabled(library.videos.isEmpty)
                    .opacity(library.videos.isEmpty ? 0.45 : 1)
                }

                section("Über") {
                    infoRow("Version", version)
                    note("Wallura für iPhone spielt Videos aus der Bibliothek ab. iOS erlaubt Apps keine Live-Wallpaper; über „Teilen“ lassen sich die Videos in Fotos sichern und dort als Hintergrund einrichten.")
                }

                section("Links") {
                    Button {
                        if let url = URL(string: "https://github.com/morretv/Wallura/releases/latest") {
                            openURL(url)
                        }
                    } label: {
                        Text("GitHub-Releases öffnen")
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(PillStyle(kind: .secondary))
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 16)
            .padding(.bottom, 12)
        }
        .background(Theme.bg)
        .confirmationDialog(
            "Bibliothek leeren?",
            isPresented: $confirmClear,
            titleVisibility: .visible
        ) {
            Button("Alle Videos löschen", role: .destructive) {
                library.clearAll()
            }
            Button("Abbrechen", role: .cancel) {}
        } message: {
            Text("Alle Videos werden aus der App entfernt.")
        }
    }

    private func section<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title)
                .font(.system(size: 14, weight: .semibold))
                .foregroundColor(Theme.text)
                .padding(.top, 10)
            Card {
                VStack(alignment: .leading, spacing: 12) {
                    content()
                }
            }
        }
    }

    private func infoRow(_ title: String, _ value: String) -> some View {
        HStack {
            Text(title)
                .font(.system(size: 13))
                .foregroundColor(Theme.muted)
            Spacer(minLength: 8)
            Text(value)
                .font(.system(size: 13, weight: .semibold))
                .foregroundColor(Theme.text)
        }
    }

    private func note(_ text: String) -> some View {
        Text(text)
            .font(.system(size: 11))
            .foregroundColor(Theme.muted)
            .fixedSize(horizontal: false, vertical: true)
    }
}
