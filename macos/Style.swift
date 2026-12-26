import AppKit

enum Ink {
    static func color(_ day: Int, _ night: Int) -> NSColor {
        NSColor(name: nil) { appearance in
            let rgb = appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? night : day
            return NSColor(srgbRed: CGFloat(rgb >> 16) / 255,
                           green: CGFloat((rgb >> 8) & 255) / 255,
                           blue: CGFloat(rgb & 255) / 255, alpha: 1)
        }
    }
    static let paper = color(0xFFFefa, 0x1c2021)
    static let sidebar = color(0xF2F3EF, 0x24292a)
    static let body = color(0x28332F, 0xE3E8E4)
    static let muted = color(0x63716A, 0xA4B2AC)
    static let accent = color(0x09705F, 0x72D4B8)
    static let selection = color(0xDDEBE4, 0x304941)
    static let ochre = color(0xA56221, 0xE3B777)
}

class Surface: NSView {
    var fill = Ink.paper { didSet { needsDisplay = true } }
    override var isFlipped: Bool { true }
    override func draw(_ dirtyRect: NSRect) {
        fill.setFill()
        bounds.fill()
    }
}

func label(_ text: String, _ size: CGFloat = 13, _ weight: NSFont.Weight = .regular,
           _ color: NSColor = Ink.body) -> NSTextField {
    let field = NSTextField(labelWithString: text)
    field.font = .systemFont(ofSize: size, weight: weight)
    field.textColor = color
    field.lineBreakMode = .byTruncatingTail
    return field
}

final class Button: NSButton {
    var clicked: () -> Void = {}
    init(_ title: String, _ icon: String, _ hint: String) {
        super.init(frame: .zero)
        self.title = title
        font = .systemFont(ofSize: 13, weight: .medium)
        toolTip = hint
        setAccessibilityLabel(hint)
        image = NSImage(systemSymbolName: icon, accessibilityDescription: hint)
        imagePosition = title.isEmpty ? .imageOnly : .imageLeading
        alignment = title.isEmpty ? .center : .left
        isBordered = false
        contentTintColor = Ink.muted
        bezelStyle = .inline
        target = self
        action = #selector(press)
    }
    @objc private func press() { clicked() }
    required init?(coder: NSCoder) { fatalError() }
}

extension String {
    var leaf: String { (self as NSString).lastPathComponent }
    var stem: String { (leaf as NSString).deletingPathExtension }
    var parentPath: String { (self as NSString).deletingLastPathComponent }
}

extension NSEvent {
    var token: String {
        switch keyCode {
        case 53: return "esc"
        case 36, 76: return "enter"
        case 123: return "left"
        case 124: return "right"
        case 125: return "down"
        case 126: return "up"
        default: break
        }
        let key = charactersIgnoringModifiers ?? ""
        return modifierFlags.contains(.control) ? "ctrl-" + key : key
    }
}
