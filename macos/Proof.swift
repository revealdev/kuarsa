import AppKit

extension App {
    // Run against a disposable starter vault only. These are the live AppKit views.
    func exercise() {
        precondition(proof && !editor.vim && note == "Welcome.md")
        func key(_ value: String, _ code: UInt16) {
            let event = NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: [],
                                         timestamp: ProcessInfo.processInfo.systemUptime,
                                         windowNumber: window.windowNumber, context: nil,
                                         characters: value, charactersIgnoringModifiers: value,
                                         isARepeat: false, keyCode: code)!
            window.sendEvent(event)
        }
        select("Reading list.md")
        key("j", 38)
        key(" ", 49)
        precondition(editor.string.hasPrefix("j #"))
        select("Welcome.md")
        setVim(true)
        key(" ", 49)
        key("e", 14)
        precondition(window.firstResponder === files)
        for (token, code) in [("g",5),("g",5),("l",37),("j",38),("h",4),
                              ("l",37),("j",38),("k",40),("l",37)] {
            key(token, UInt16(code))
        }
        precondition(note == "Journal/First light.md")
        key("w", 13)
        key("d", 2)
        key("w", 13)
        precondition(editor.string.hasPrefix("# light"))
        editor.press("A")
        editor.insertText(" Check the tide.", replacementRange: editor.selectedRange())
        editor.press("esc")
        precondition(save())
        let body = try! String(contentsOf: root!.appendingPathComponent(note!), encoding: .utf8)
        precondition(body.contains("Check the tide."))
        select("Welcome.md")
        window.setContentSize(NSSize(width: 850, height: 630))
        snapshot("compact")
        window.setContentSize(NSSize(width: 1100, height: 740))
        snapshot("editor")
        run("read")
        precondition(!ui.readPane.isHidden && !ui.reader.string.contains("[["))
        snapshot("reading")
        run("read")
        key(" ", 49)
        key("/", 44)
        precondition(picker.kind == "search" && !picker.isHidden)
        picker.query.stringValue = "tide"
        query("tide")
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
            precondition(self.picker.results.rows.count >= 3)
            self.snapshot("search")
            self.picker.results.activate(self.picker.results.rows[2])
            precondition(self.note == "Journal/Tide pools.md")
            precondition(self.editor.selectedRange().location == "# Tide pools\n\n".utf16.count)
            precondition(self.picker.isHidden && self.window.firstResponder === self.editor)
            print("PASS native tree, modal editing, save, search and result focus")
            NSApp.terminate(nil)
        }
    }

    func snapshot(_ name: String) {
        ui.layoutSubtreeIfNeeded()
        window.display()
        if name == "editor" || name == "compact" {
            let textWidth = editor.textContainer!.containerSize.width
            print("Layout", name, ui.scroll.contentSize.width, editor.bounds.width, textWidth)
            precondition(textWidth <= ui.scroll.contentSize.width)
        }
        let bitmap = ui.bitmapImageRepForCachingDisplay(in: ui.bounds)!
        ui.cacheDisplay(in: ui.bounds, to: bitmap)
        let png = bitmap.representation(using: .png, properties: [:])!
        try! png.write(to: URL(fileURLWithPath: "build/\(name).png"))
    }
}
