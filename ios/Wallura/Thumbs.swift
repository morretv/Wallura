import AVFoundation
import Combine
import UIKit

/// Erzeugt Vorschaubilder im Hintergrund und hält sie im Speicher.
final class Thumbs: ObservableObject {
    @Published private(set) var images: [UUID: UIImage] = [:]
    private var running: Set<UUID> = []

    func image(for video: WalluraVideo, url: URL) -> UIImage? {
        if let image = images[video.id] {
            return image
        }
        guard !running.contains(video.id) else { return nil }
        running.insert(video.id)

        DispatchQueue.global(qos: .utility).async { [weak self] in
            let asset = AVURLAsset(url: url)
            let generator = AVAssetImageGenerator(asset: asset)
            generator.appliesPreferredTrackTransform = true
            generator.maximumSize = CGSize(width: 480, height: 480)
            let time = CMTime(seconds: 0.5, preferredTimescale: 600)
            guard let cgImage = try? generator.copyCGImage(at: time, actualTime: nil) else { return }
            let image = UIImage(cgImage: cgImage)
            DispatchQueue.main.async {
                self?.images[video.id] = image
                self?.running.remove(video.id)
            }
        }

        return nil
    }
}
