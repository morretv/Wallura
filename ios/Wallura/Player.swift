import AVFoundation
import Combine

/// Ein gemeinsamer Abspieler für Vorschau und Dock.
final class Player: ObservableObject {
    @Published private(set) var video: WalluraVideo?
    @Published private(set) var isPlaying = false

    let player = AVPlayer()
    private var endObserver: NSObjectProtocol?

    init() {
        player.actionAtItemEnd = .none
        endObserver = NotificationCenter.default.addObserver(
            forName: .AVPlayerItemDidPlayToEndTime,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            guard let self else { return }
            self.player.seek(to: .zero)
            self.player.play()
        }
    }

    deinit {
        if let endObserver {
            NotificationCenter.default.removeObserver(endObserver)
        }
    }

    func play(_ video: WalluraVideo, url: URL) {
        if let current = self.video, current.id == video.id, player.currentItem != nil {
            player.play()
            isPlaying = true
            return
        }
        self.video = video
        player.replaceCurrentItem(with: AVPlayerItem(url: url))
        player.play()
        isPlaying = true
    }

    func toggle() {
        guard player.currentItem != nil else { return }
        if isPlaying {
            player.pause()
        } else {
            player.play()
        }
        isPlaying.toggle()
    }

    func stop() {
        player.pause()
        player.replaceCurrentItem(with: nil)
        video = nil
        isPlaying = false
    }

    func playNext(in list: [WalluraVideo], url: (WalluraVideo) -> URL) {
        guard !list.isEmpty else { return }
        let index = list.firstIndex { $0.id == video?.id }
        let next = list[((index ?? -1) + 1) % list.count]
        play(next, url: url(next))
    }
}
