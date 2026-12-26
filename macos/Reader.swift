import AppKit

// A separate, read-only text system keeps markup, undo history and caret intact.
final class Reader: NSTextView {
    var follow: (String) -> Void = { _ in }
    var exit: () -> Void = {}
    private static let target = NSAttributedString.Key("KuarsaNote")
    private static let inline = try! NSRegularExpression(
        pattern: #"\[\[[^\]]+\]\]|\*\*[^*]+\*\*|\x60[^\x60]+\x60|\*[^*]+\*"#
    )

    func render(_ text: String) {
        isEditable = false
        drawsBackground = false
        isVerticallyResizable = true
        isHorizontallyResizable = false
        maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        autoresizingMask = [.width]
        textContainer?.widthTracksTextView = true
        textContainerInset = NSSize(width: 22, height: 24)
        let result = NSMutableAttributedString(string: "")
        var fenced = false
        for line in text.components(separatedBy: .newlines) {
            var source = line
            if source.hasPrefix(String(repeating: "\u{60}", count: 3)) {
                fenced.toggle()
                continue
            }
            let style = NSMutableParagraphStyle()
            style.lineSpacing = 6
            style.paragraphSpacing = source.isEmpty ? 0 : 6
            var font = NSFont.systemFont(ofSize: source.isEmpty ? 7 : 17)
            var color = Ink.body
            let level = source.prefix { $0 == "#" }.count
            if fenced {
                font = .monospacedSystemFont(ofSize: 14, weight: .regular)
                color = Ink.ochre
            } else if (1...6).contains(level), source.dropFirst(level).first == " " {
                source = String(source.dropFirst(level+1))
                let size: CGFloat = level == 1 ? 34 : (level == 2 ? 23 : 19)
                font = .systemFont(ofSize: size, weight: .bold)
                if let desc = font.fontDescriptor.withDesign(.serif) {
                    font = NSFont(descriptor: desc, size: size) ?? font
                }
                style.paragraphSpacingBefore = level == 1 ? 0 : 10
                style.paragraphSpacing = 11
            } else if source.hasPrefix("> ") {
                source = "│   " + source.dropFirst(2)
                color = Ink.muted
            } else if source.hasPrefix("- [ ] ") || source.hasPrefix("- [x] ") {
                source = (source.hasPrefix("- [x] ") ? "☑   " : "☐   ") + source.dropFirst(6)
            } else if source.hasPrefix("- ") || source.hasPrefix("* ") {
                source = "•   " + source.dropFirst(2)
                style.headIndent = 21
            }
            let attrs: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: color, .paragraphStyle: style]
            let part = NSMutableAttributedString(string: source + "\n", attributes: attrs)
            if !fenced {
                let raw = source as NSString
                for token in Self.inline.matches(in: source, range: NSRange(location: 0, length: raw.length)).reversed() {
                    var a = attrs
                    let value = raw.substring(with: token.range)
                    let width = value.hasPrefix("[[") || value.hasPrefix("**") ? 2 : 1
                    var display = String(value.dropFirst(width).dropLast(width))
                    if value.hasPrefix("[[") {
                        a[Self.target] = display
                        display = display.components(separatedBy: "|").last ?? display
                        a[.foregroundColor] = Ink.accent
                        a[.underlineStyle] = NSUnderlineStyle.single.rawValue
                        a[.cursor] = NSCursor.pointingHand
                    } else if value.hasPrefix("**") {
                        a[.font] = NSFont.boldSystemFont(ofSize: font.pointSize)
                    } else if value.hasPrefix("*") {
                        a[.font] = NSFontManager.shared.convert(font, toHaveTrait: .italicFontMask)
                    } else {
                        a[.foregroundColor] = Ink.ochre
                        a[.font] = NSFont.monospacedSystemFont(ofSize: 14, weight: .medium)
                    }
                    part.replaceCharacters(in: token.range, with: NSAttributedString(string: display, attributes: a))
                }
            }
            result.append(part)
        }
        textStorage?.setAttributedString(result)
        scrollToBeginningOfDocument(nil)
    }

    override func mouseDown(with event: NSEvent) {
        let i = characterIndexForInsertion(at: convert(event.locationInWindow, from: nil))
        if let storage = textStorage, i < storage.length,
           let name = storage.attribute(Self.target, at: i, effectiveRange: nil) as? String {
            follow(name)
        } else { super.mouseDown(with: event) }
    }

    override func keyDown(with event: NSEvent) {
        switch event.token {
        case "esc": exit()
        case "j": scrollLineDown(nil)
        case "k": scrollLineUp(nil)
        default: super.keyDown(with: event)
        }
    }
}

extension App {
    func reading(_ on: Bool) {
        if on == ui.readPane.isHidden {
            if on, note != nil {
                ui.reader.render(editor.string)
                ui.readPane.isHidden = false
                ui.scroll.isHidden = true
                ui.mode.stringValue = "READING"
                window.makeFirstResponder(ui.reader)
            } else if !on {
                ui.readPane.isHidden = true
                ui.scroll.isHidden = note == nil
                editor.resetMode()
                if note != nil { window.makeFirstResponder(editor) }
            }
            ui.read.contentTintColor = ui.readPane.isHidden ? Ink.muted : Ink.accent
        }
    }
}
