import SwiftUI

/// Dieselben Farbtöne wie am PC und auf dem Handy (wallura_theme.py, colors.xml).
enum Theme {
    static let bg = Color(hex: 0x0B0E14)
    static let surface = Color(hex: 0x121823)
    static let surface2 = Color(hex: 0x1A2130)
    static let border = Color(hex: 0x2C374A)
    static let accent = Color(hex: 0x5CC8FF)
    static let accentDim = Color(hex: 0x12344A)
    static let violet = Color(hex: 0x9674FF)
    static let text = Color(hex: 0xF3F5F9)
    static let muted = Color(hex: 0x98A3B5)
    static let dim = Color(hex: 0x6E7888)
    static let onAccent = Color(hex: 0x06202E)
    static let danger = Color(hex: 0xFF8A8E)
    static let dangerBorder = Color(hex: 0x5A2A2E)
    static let thumbBg = Color(hex: 0x0B0D10)
}

extension Color {
    init(hex: UInt32) {
        self.init(
            .sRGB,
            red: Double((hex >> 16) & 0xFF) / 255.0,
            green: Double((hex >> 8) & 0xFF) / 255.0,
            blue: Double(hex & 0xFF) / 255.0,
            opacity: 1.0
        )
    }
}

/// Karte mit dunkler Fläche und feiner Kante.
struct Card<Content: View>: View {
    private let content: Content

    init(@ViewBuilder content: () -> Content) {
        self.content = content()
    }

    var body: some View {
        content
            .padding(14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .fill(Theme.surface)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .stroke(Theme.border, lineWidth: 1)
            )
    }
}

/// Knopf im Stil der App: primär, sekundär, ghost, gefährlich und Chips.
struct PillStyle: ButtonStyle {
    enum Kind {
        case primary
        case secondary
        case ghost
        case danger
        case chipOn
        case chipOff
    }

    var kind: Kind = .primary

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: kind == .chipOn || kind == .chipOff ? 12 : 13,
                          weight: kind == .primary ? .semibold : .regular))
            .foregroundColor(foreground)
            .padding(.horizontal, kind == .chipOn || kind == .chipOff ? 14 : 16)
            .padding(.vertical, kind == .chipOn || kind == .chipOff ? 8 : 10)
            .frame(minHeight: kind == .chipOn || kind == .chipOff ? 34 : 44)
            .background(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .fill(background)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .stroke(borderColor, lineWidth: 1)
            )
            .opacity(configuration.isPressed ? 0.7 : 1)
    }

    private var foreground: Color {
        switch kind {
        case .primary: return Theme.onAccent
        case .danger: return Theme.danger
        case .ghost, .chipOff: return Theme.muted
        case .secondary, .chipOn: return Theme.text
        }
    }

    private var background: Color {
        switch kind {
        case .primary: return Theme.accent
        case .secondary: return Theme.surface2
        case .ghost: return Color.clear
        case .danger: return Color(hex: 0x1E1418)
        case .chipOn: return Theme.accentDim
        case .chipOff: return Theme.surface2
        }
    }

    private var borderColor: Color {
        switch kind {
        case .primary: return Theme.accent
        case .danger: return Theme.dangerBorder
        case .chipOn: return Theme.accent
        default: return Theme.border
        }
    }
}
