import AppKit

final class Editor: NSTextView {
    var command: (String) -> Void = { _ in }
    var status: (String) -> Void = { _ in }
    var follow: (String) -> Void = { _ in }
    var vim = false { didSet { resetMode() } }
    private var mode = "NORMAL"
    private var snapshotNeeded = true
    private static let wiki = try! NSRegularExpression(pattern: #"\[\[([^\]\n]+)\]\]"#)
    private static let emphasis = try! NSRegularExpression(pattern: #"\*\*[^\n*]+\*\*"#)
    private static let code = try! NSRegularExpression(pattern: #"\x60[^\n\x60]+\x60"#)

    private static var body: [NSAttributedString.Key: Any] {
        let p = NSMutableParagraphStyle()
        p.lineBreakMode = .byWordWrapping
        p.lineSpacing = 5
        p.paragraphSpacing = 5
        return [.font: NSFont.systemFont(ofSize: 16), .foregroundColor: Ink.body, .paragraphStyle: p]
    }

    func configure() {
        isRichText = false
        isAutomaticQuoteSubstitutionEnabled = false
        isAutomaticDashSubstitutionEnabled = false
        isAutomaticTextReplacementEnabled = false
        isAutomaticSpellingCorrectionEnabled = false
        isAutomaticLinkDetectionEnabled = false
        isContinuousSpellCheckingEnabled = false
        allowsUndo = true
        minSize = .zero
        isVerticallyResizable = true
        isHorizontallyResizable = false
        maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        autoresizingMask = []
        textContainer?.widthTracksTextView = true
        textContainerInset = NSSize(width: 22, height: 24)
        backgroundColor = Ink.paper
        insertionPointColor = Ink.accent
        selectedTextAttributes = [.backgroundColor: Ink.selection, .foregroundColor: Ink.body]
        typingAttributes = Self.body
        setAccessibilityLabel("Markdown editor")
    }

    func load(_ body: String, line: Int = 0) {
        undoManager?.removeAllActions()
        string = body
        highlight(full: true)
        var location = 0
        let text = body as NSString
        if line > 1 {
            for _ in 1..<line where location < text.length {
                location = NSMaxRange(text.lineRange(for: NSRange(location: location, length: 0)))
            }
        }
        move(to: NSRange(location: location, length: 0))
        resetMode()
    }

    func move(to range: NSRange) {
        setSelectedRange(range)
        scrollRangeToVisible(range)
    }

    override func didChangeText() {
        snapshotNeeded = true
        highlight(full: false)
        super.didChangeText()
    }

    private func highlight(full: Bool) {
        guard let storage = textStorage else { return }
        let text = storage.string as NSString
        let range = full ? NSRange(location: 0, length: text.length) : text.paragraphRange(for: selectedRange())
        storage.beginEditing()
        storage.setAttributes(Self.body, range: range)
        var start = range.location
        while start < NSMaxRange(range) {
            let line = text.lineRange(for: NSRange(location: start, length: 0))
            let source = text.substring(with: line)
            let level = source.prefix { $0 == "#" }.count
            if (1...6).contains(level), source.dropFirst(level).first == " " {
                let size: CGFloat = level == 1 ? 31 : (level == 2 ? 21 : 18)
                let p = NSMutableParagraphStyle()
                p.paragraphSpacing = 9
                p.paragraphSpacingBefore = level == 1 ? 0 : 10
                let font = NSFont.systemFont(ofSize: size, weight: .bold)
                let descriptor = font.fontDescriptor.withDesign(.serif) ?? font.fontDescriptor
                storage.addAttributes([.font: NSFont(descriptor: descriptor, size: size) ?? font,
                                       .paragraphStyle: p], range: line)
                storage.addAttribute(.foregroundColor, value: Ink.accent,
                                     range: NSRange(location: start, length: level))
            } else if source.hasPrefix("> ") {
                storage.addAttribute(.foregroundColor, value: Ink.muted, range: line)
            } else if source.hasPrefix("- ") {
                storage.addAttribute(.foregroundColor, value: Ink.accent,
                                     range: NSRange(location: start, length: 1))
            }
            start = NSMaxRange(line)
        }
        for match in Self.wiki.matches(in: storage.string, range: range) {
            storage.addAttributes([.foregroundColor: Ink.accent, .backgroundColor: Ink.selection], range: match.range)
        }
        for match in Self.emphasis.matches(in: storage.string, range: range) {
            storage.addAttribute(.font, value: NSFont.systemFont(ofSize: 16, weight: .semibold), range: match.range)
        }
        for match in Self.code.matches(in: storage.string, range: range) {
            storage.addAttributes([.foregroundColor: Ink.ochre,
                                   .font: NSFont.monospacedSystemFont(ofSize: 14, weight: .regular)], range: match.range)
        }
        storage.endEditing()
        typingAttributes = Self.body
    }

    func followLink(at position: Int) {
        let text = string as NSString
        let line = text.lineRange(for: NSRange(location: min(position, text.length), length: 0))
        for m in Self.wiki.matches(in: string, range: line) where NSLocationInRange(position, m.range) {
            follow(text.substring(with: m.range(at: 1)))
            return
        }
        NSSound.beep()
    }

    override func mouseDown(with event: NSEvent) {
        if event.modifierFlags.contains(.command) {
            followLink(at: characterIndexForInsertion(at: convert(event.locationInWindow, from: nil)))
        } else {
            if vim && mode != "INSERT" { resetMode() }
            super.mouseDown(with: event)
            if vim { status(mode) }
        }
    }

    func resetMode() {
        _ = try? Core.call("reset")
        snapshotNeeded = true
        mode = "NORMAL"
        status(vim ? mode : "")
        needsDisplay = true
    }

    override func drawInsertionPoint(in rect: NSRect, color: NSColor, turnedOn flag: Bool) {
        if vim && mode == "NORMAL" && flag {
            Ink.accent.withAlphaComponent(0.62).setFill()
            NSRect(x: rect.minX, y: rect.minY, width: 8, height: rect.height).fill()
        } else {
            super.drawInsertionPoint(in: rect, color: color, turnedOn: flag)
        }
    }

    override func keyDown(with event: NSEvent) {
        let token = event.token
        guard vim, !event.modifierFlags.contains(.command), mode != "INSERT" || token == "esc" else {
            super.keyDown(with: event)
            return
        }
        let arrows = ["left":"h", "right":"l", "up":"k", "down":"j"]
        press(arrows[token] ?? token)
    }

    func press(_ key: String) {
        var fields: Object = ["offset": selectedRange().location, "key": key]
        if snapshotNeeded { fields["text"] = string }
        guard let reply = try? Core.call("key", fields),
              let newMode = reply["mode"] as? String,
              let start = reply["start"] as? Int, let length = reply["length"] as? Int,
              let cursor = reply["cursor"] as? Int else { NSSound.beep(); return }
        snapshotNeeded = false
        if newMode != mode { breakUndoCoalescing() }
        mode = newMode
        let prefix = (reply["pending"] as? String ?? "").replacingOccurrences(of: " ", with: "SPC ")
        status(mode + (prefix.isEmpty ? "" : "   " + prefix))
        let range = NSRange(location: start, length: length)
        guard NSMaxRange(range) <= (string as NSString).length else { resetMode(); return }
        if let action = reply["action"] as? String, !action.isEmpty {
            if action == "undo" { undoManager?.undo() }
            else if action == "redo" { undoManager?.redo() }
            else { command(action) }
        } else if let value = reply["insert"] as? String {
            insertText(value, replacementRange: range)
            move(to: NSRange(location: min(cursor, (string as NSString).length), length: 0))
        } else {
            setSelectedRange(range)
            scrollRangeToVisible(NSRange(location: cursor, length: 0))
        }
    }
}
