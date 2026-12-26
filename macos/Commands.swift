import AppKit

extension App {
    func installMenus() {
        let bar = NSMenu()
        func menu(_ title: String) -> NSMenu {
            let menu = NSMenu(title: title)
            let item = NSMenuItem()
            item.submenu = menu
            bar.addItem(item)
            return menu
        }
        func add(_ menu: NSMenu, _ name: String, _ key: String, _ command: String, shift: Bool = false) {
            let item = menu.addItem(withTitle: name, action: #selector(menuAction(_:)), keyEquivalent: key)
            item.target = self
            item.representedObject = command
            if shift { item.keyEquivalentModifierMask = [.command,.shift] }
        }
        let app = menu("Kuarsa")
        app.addItem(withTitle: "About Kuarsa", action: #selector(NSApplication.orderFrontStandardAboutPanel(_:)), keyEquivalent: "")
        add(app, "Toggle Vim Mode", ",", "vim")
        app.addItem(.separator())
        app.addItem(withTitle: "Quit Kuarsa", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        let file = menu("File")
        add(file, "New Note…", "n", "new")
        add(file, "New Folder…", "n", "folder", shift: true)
        add(file, "Open Vault…", "o", "open")
        add(file, "Refresh Vault", "r", "refresh")
        add(file, "Save", "s", "save")
        add(file, "Save a Copy…", "s", "copy", shift: true)
        add(file, "Rename or Move Note…", "", "rename")
        add(file, "Move Note to Trash…", "", "trash")
        add(file, "Show in Finder", "", "reveal")
        let edit = menu("Edit")
        for (title, name, key) in [("Undo","undo:","z"),("Redo","redo:","Z"),("Cut","cut:","x"),
                                   ("Copy","copy:","c"),("Paste","paste:","v"),("Select All","selectAll:","a")] {
            edit.addItem(withTitle: title, action: NSSelectorFromString(name), keyEquivalent: key)
        }
        add(edit, "Find in Note…", "f", "find")
        add(edit, "Find Next", "g", "next")
        add(edit, "Search Vault", "f", "search", shift: true)
        let view = menu("View")
        add(view, "Quick Open", "p", "files")
        add(view, "Toggle Reading View", "e", "read")
        add(view, "Backlinks", "b", "links", shift: true)
        add(view, "Toggle Sidebar", "\\", "sidebar")
        add(view, "Focus Tree", "1", "tree")
        add(view, "Focus Editor", "2", "editor")
        add(view, "Back", "[", "back")
        add(view, "Forward", "]", "forward")
        add(menu("Help"), "Keyboard Shortcuts", "/", "help")
        NSApp.mainMenu = bar
    }

    @objc func menuAction(_ item: NSMenuItem) {
        if let action = item.representedObject as? String { run(action) }
    }

    func run(_ action: String) {
        guard !busy else { return }
        if !picker.isHidden { dismiss() }
        if action != "read" { reading(false) }
        switch action {
        case "read": reading(ui.readPane.isHidden)
        case "open":
            let panel = NSOpenPanel()
            panel.canChooseDirectories = true
            panel.canChooseFiles = false
            panel.canCreateDirectories = true
            panel.prompt = "Open Vault"
            if panel.runModal() == .OK, let url = panel.url { open(url) }
        case "refresh": if let root { open(root, preferred: note) }
        case "save": save()
        case "copy": if note != nil { create(folder: false, proposed: "Copy", copy: true) }
        case "rename", "trash": manageNote(trash: action == "trash")
        case "reveal":
            if let root { NSWorkspace.shared.activateFileViewerSelecting([root.appendingPathComponent(note ?? "")]) }
        case "new", "folder": create(folder: action == "folder")
        case "tree": focusTree()
        case "editor":
            if note != nil { editor.resetMode(); window.makeFirstResponder(editor) }
        case "sidebar":
            ui.sidebar.isHidden.toggle()
            ui.needsLayout = true
            if ui.sidebar.isHidden { run("editor") }
        case "links", "files", "search": present(action)
        case "follow": editor.followLink(at: editor.selectedRange().location)
        case "back", "forward":
            guard let current = note, save() else { return }
            if action == "back", let destination = history.popLast() {
                future.append(current)
                select(destination, remember: false)
            } else if action == "forward", let destination = future.popLast() {
                history.append(current)
                select(destination, remember: false)
            }
        case "vim": toggleVim()
        case "ex":
            guard let cmd = prompt(":", value: "", button: "Run") else { return }
            switch cmd {
            case "w", "write": save()
            case "q", "wq", "x": window.performClose(nil)
            case "e", "edit": run("refresh")
            case "Ex", "Explore": run("tree")
            case "files": run("files")
            case "set novim": setVim(false)
            default: report(CoreError(message: "Unknown command: \(cmd)"))
            }
        case "find":
            if let q = prompt("Find in Note", value: findQuery, button: "Find") {
                findQuery = q
                find(backward: false)
            }
        case "next", "previous": find(backward: action == "previous")
        case "help":
            let panel = NSAlert()
            panel.messageText = "Kuarsa shortcuts"
            panel.informativeText = """
            ⌘P  Quick open     ⇧⌘F  Search vault
            ⌘1  Tree     ⌘2  Editor     ⇧⌘B  Backlinks
            ⌘-click  Follow a [[wiki link]]

            Vim mode   ·   Toggle with ⌘,
            Space f f  Files     Space /  Search
            Space e  Tree     Space f s  Save
            h j k l  Navigate     gg / G  First / last
            i a o  Insert     v V  Select     Esc  Normal
            d c y  Operators     p  Paste     u  Undo
            /  Find     n N  Repeat     gf  Follow link
            Tree   ·   h parent   l open   a new   Esc editor
            """
            panel.runModal()
        default: break
        }
    }

    func prompt(_ title: String, value: String, button: String) -> String? {
        let dialog = NSAlert()
        dialog.messageText = title
        let input = NSTextField(frame: NSRect(x: 0, y: 0, width: 330, height: 26))
        input.stringValue = value
        dialog.accessoryView = input
        dialog.addButton(withTitle: button)
        dialog.addButton(withTitle: "Cancel")
        dialog.window.initialFirstResponder = input
        guard dialog.runModal() == .alertFirstButtonReturn else { return nil }
        let trimmed = input.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? nil : trimmed
    }

    func manageNote(trash: Bool) {
        guard let path = note, let root, save() else { return }
        var destination: String?
        if trash {
            let alert = NSAlert()
            alert.messageText = "Move \(path) to Trash?"
            alert.addButton(withTitle: "Cancel")
            alert.addButton(withTitle: "Move to Trash")
            guard alert.runModal() == .alertSecondButtonReturn else { return }
        } else {
            guard var name = prompt("Rename or Move Note", value: path, button: "Move") else { return }
            if !name.lowercased().hasSuffix(".md") { name += ".md" }
            if name == path { return }
            destination = name
        }
        func location(_ name: String, existing: Bool) throws -> URL {
            let result = try Core.call("location", ["path": name, "existing": existing])
            guard let url = result["url"] as? String else { throw CoreError(message: "Invalid path") }
            return URL(fileURLWithPath: url)
        }
        do {
            try Core.io.sync {
                let source = try location(path, existing: true)
                if let destination {
                    try FileManager.default.moveItem(at: source, to: location(destination, existing: false))
                } else {
                    try FileManager.default.trashItem(at: source, resultingItemURL: nil)
                }
            }
            showEmpty()
            open(root, preferred: destination)
        } catch { report(error) }
    }

    func create(folder: Bool, proposed: String = "", copy: Bool = false) {
        guard root != nil, copy || save() else { return }
        let current = files.current
        let dir = current.map { $0.folder ? $0.path : $0.path.parentPath } ?? ""
        let prefix = dir.isEmpty || proposed.contains("/") ? "" : dir + "/"
        guard var name = prompt(copy ? "Save a Copy" : (folder ? "New Folder" : "New Note"),
                                value: prefix + proposed, button: "Create") else { return }
        if !folder && !name.lowercased().hasSuffix(".md") { name += ".md" }
        let body = copy ? editor.string : "# " + name.stem + "\n\n"
        do {
            let data = try Core.io.sync {
                try Core.call("create", ["path": name, "folder": folder, "text": body])
            }
            tree.load(data)
            tree.reveal(name)
            if folder {
                files.display(tree.visible(), selecting: name)
                focusTree()
            } else {
                if copy { dirty = false; autosave?.invalidate() }
                select(name)
                editor.move(to: NSRange(location: (body as NSString).length, length: 0))
                if editor.vim { editor.press("i") }
            }
        } catch { report(error) }
    }
}
