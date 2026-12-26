import AppKit

extension App {
    // Run against a disposable starter vault only. These are the live AppKit views.
    func exercise() {
        precondition(proof && !editor.vim && note == "Welcome.md")
        setVim(true)
        editor.press(" ")
        editor.press("e")
        precondition(window.firstResponder === files)
        for key in ["g","g","l","j","h","l","j","k","l"] { _ = treeKey(key) }
        precondition(note == "Journal/First light.md")
        editor.press("A")
        editor.insertText(" Check the tide.", replacementRange: editor.selectedRange())
        editor.press("esc")
        precondition(save())
        let body = try! String(contentsOf: root!.appendingPathComponent(note!), encoding: .utf8)
        precondition(body.contains("Check the tide."))
        select("Welcome.md")
        snapshot("editor")
        run("read")
        precondition(!ui.readPane.isHidden && !ui.reader.string.contains("[["))
        snapshot("reading")
        run("read")
        editor.press(" ")
        editor.press("/")
        precondition(picker.kind == "search" && !picker.isHidden)
        picker.query.stringValue = "tide"
        query("tide")
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
            precondition(self.picker.results.rows.count >= 3)
            self.snapshot("search")
            self.picker.results.activate(self.picker.results.rows[0])
            precondition(self.picker.isHidden && self.window.firstResponder === self.editor)
            print("PASS native tree, modal editing, save, search and result focus")
            NSApp.terminate(nil)
        }
    }

    func snapshot(_ name: String) {
        ui.layoutSubtreeIfNeeded()
        window.display()
        let bitmap = ui.bitmapImageRepForCachingDisplay(in: ui.bounds)!
        ui.cacheDisplay(in: ui.bounds, to: bitmap)
        let png = bitmap.representation(using: .png, properties: [:])!
        try! png.write(to: URL(fileURLWithPath: "build/\(name).png"))
    }
}
