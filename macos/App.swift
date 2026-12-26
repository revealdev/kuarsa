import AppKit

final class App: NSObject, NSApplicationDelegate, NSWindowDelegate, NSTextViewDelegate {
    let ui = Workspace(frame: NSRect(x: 0, y: 0, width: 1100, height: 740))
    lazy var window = NSWindow(contentRect: ui.bounds, styleMask: [.titled, .closable, .miniaturizable, .resizable],
                               backing: .buffered, defer: false)
    var root: URL?
    var note: String?
    var tree = Tree()
    var history = [String]()
    var future = [String]()
    var dirty = false
    var busy = false
    var revision = 0
    var autosave: Timer?
    var treePrefix = ""
    var findQuery = ""
    let proof = CommandLine.arguments.contains("--proof")
    let defaults = UserDefaults.standard
    var editor: Editor { ui.editor }
    var files: Browser { ui.files }
    var picker: Picker { ui.picker }

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.regular)
        installMenus()
        window.delegate = self
        window.title = "Kuarsa"
        window.minSize = NSSize(width: 830, height: 570)
        window.contentView = ui
        window.center()
        window.isReleasedWhenClosed = false
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        bind()
        setVim(!proof && defaults.bool(forKey: "vim"))
        showEmpty()
        do {
            if !proof, let path = defaults.string(forKey: "vault") {
                open(URL(fileURLWithPath: path), preferred: defaults.string(forKey: "note"))
            } else {
                let url = try starter()
                open(url, preferred: "Welcome.md")
            }
        } catch { report(error) }
    }

    func windowShouldClose(_ sender: NSWindow) -> Bool { save() }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        save() ? .terminateNow : .terminateCancel
    }

    func bind() {
        editor.delegate = self
        ui.reader.follow = { [weak self] in self?.follow($0) }
        ui.reader.exit = { [weak self] in self?.reading(false) }
        ui.read.clicked = { [weak self] in self?.run("read") }
        editor.command = { [weak self] in self?.run($0) }
        editor.status = { [weak self] mode in self?.displayMode(mode) }
        editor.follow = { [weak self] in self?.follow($0) }
        files.handle = { [weak self] in self?.treeKey($0) ?? false }
        files.activate = { [weak self] row in self?.activate(row) }
        picker.search = { [weak self] in self?.query($0) }
        picker.close = { [weak self] in self?.dismiss() }
        picker.results.activate = { [weak self] row in
            self?.dismiss()
            self?.select(row.path, line: row.line)
        }
        ui.vim.target = self
        ui.vim.action = #selector(toggleVim)
        for (button, action) in [(ui.vault,"open"), (ui.search,"search"), (ui.browse,"files"),
                                 (ui.newNote,"new"), (ui.newFolder,"folder"), (ui.toggle,"sidebar"),
                                 (ui.back,"back"), (ui.forward,"forward"), (ui.links,"links"), (ui.help,"help")] {
            button.clicked = { [weak self] in self?.run(action) }
        }
        NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            guard let self, event.window == self.window, !self.picker.isHidden else { return event }
            switch event.token {
            case "esc": self.dismiss()
            case "ctrl-j", "ctrl-n", "down": self.picker.results.choose(self.picker.results.selectedRow+1)
            case "ctrl-k", "ctrl-p", "up": self.picker.results.choose(self.picker.results.selectedRow-1)
            case "enter":
                if let row = self.picker.results.current { self.picker.results.activate(row) }
            default: return event
            }
            return nil
        }
    }

    func report(_ error: Error) {
        if proof { fatalError(error.localizedDescription) }
        NSAlert(error: error).runModal()
    }

    func showEmpty() {
        note = nil
        editor.load("")
        ui.empty.isHidden = false
        ui.scroll.isHidden = true
        ui.title.stringValue = "Kuarsa"
        ui.position.stringValue = ""
        ui.state.stringValue = ""
        ui.mode.stringValue = ""
        focusTree()
    }

    func open(_ url: URL, preferred: String? = nil) {
        guard !busy, save() else { return }
        reading(false)
        busy = true
        editor.isEditable = false
        ui.state.stringValue = "Indexing…"
        Core.io.async {
            let result = Result { try Core.call("open", ["path": url.path]) }
            DispatchQueue.main.async {
                self.busy = false
                self.editor.isEditable = true
                self.ui.state.stringValue = ""
                do {
                    let listing = try result.get()
                    if self.root != url { self.tree = Tree() }
                    self.root = url
                    self.note = nil
                    self.history.removeAll()
                    self.future.removeAll()
                    self.tree.load(listing)
                    self.ui.vault.title = " " + url.lastPathComponent
                    if !self.proof { self.defaults.set(url.path, forKey: "vault") }
                    let paths = listing["notes"] as? [String] ?? []
                    self.files.display(self.tree.visible())
                    if let first = preferred.flatMap({ paths.contains($0) ? $0 : nil }) ?? paths.first {
                        self.select(first)
                    } else { self.showEmpty() }
                    if let count = listing["skipped"] as? Int, count > 0 {
                        self.report(CoreError(message: "\(count) unreadable files or folders skipped. Use UTF-8 Markdown."))
                    }
                    if self.proof { self.exercise() }
                } catch { self.report(error) }
            }
        }
    }

    func select(_ path: String, line: Int = 0, remember: Bool = true) {
        guard !busy, save() else { return }
        do {
            let data = try Core.io.sync { try Core.call("read", ["path": path]) }
            if remember, let old = note, old != path {
                history.append(old)
                future.removeAll()
            }
            reading(false)
            note = path
            if !proof { defaults.set(path, forKey: "note") }
            tree.reveal(path)
            if let index = files.rows.firstIndex(where: { $0.path == path }) {
                files.choose(index)
            } else {
                files.display(tree.visible(), selecting: path)
            }
            ui.scroll.isHidden = false
            ui.empty.isHidden = true
            ui.title.stringValue = (path as NSString).deletingPathExtension.replacingOccurrences(of: "/", with: "   ›   ")
            window.title = "Kuarsa  —  " + path.stem
            editor.load(data["text"] as? String ?? "", line: line)
            ui.state.stringValue = "Saved"
            ui.back.isEnabled = !history.isEmpty
            ui.forward.isEnabled = !future.isEmpty
            window.makeFirstResponder(editor)
            updateStats()
        } catch { report(error) }
    }

    func textDidChange(_ notification: Notification) {
        guard note != nil else { return }
        revision += 1
        dirty = true
        ui.state.stringValue = "Edited"
        autosave?.invalidate()
        autosave = Timer.scheduledTimer(withTimeInterval: 0.45, repeats: false) { [weak self] _ in
            self?.saveLater()
        }
    }

    func saveLater() {
        guard dirty, let path = note else { return }
        let version = revision, body = editor.string
        ui.state.stringValue = "Saving…"
        updateStats()
        Core.io.async {
            let result = Result { try Core.call("save", ["path": path, "text": body]) }
            DispatchQueue.main.async {
                guard self.note == path, self.revision == version, self.dirty else { return }
                switch result {
                case .success:
                    self.dirty = false
                    self.ui.state.stringValue = "Saved"
                case .failure(let error):
                    self.ui.state.stringValue = "Save failed"
                    self.report(error)
                }
            }
        }
    }

    @discardableResult func save() -> Bool {
        autosave?.invalidate()
        guard dirty, let path = note else { return true }
        let body = editor.string
        do {
            _ = try Core.io.sync { try Core.call("save", ["path": path, "text": body]) }
            dirty = false
            ui.state.stringValue = "Saved"
            return true
        } catch {
            ui.state.stringValue = "Save failed"
            report(error)
            return false
        }
    }

    func displayMode(_ mode: String) {
        ui.mode.stringValue = mode
        if let leader = mode.range(of: "SPC ") {
            let prefix = String(mode[leader.upperBound...])
            ui.position.stringValue = [
                "": "f  Files     /  Search     e  Tree     ?  Help",
                "f": "f  Open     n  New     s  Save     t  Tree",
                "w": "h  Tree     l  Editor",
                "b": "b  Open     l  Backlinks",
                "s": "s  Search vault",
                "t": "t  Toggle sidebar"
            ][prefix] ?? ""
        } else {
            ui.position.stringValue = stats
        }
    }

    var stats = ""
    func updateStats() {
        let words = editor.string.split(whereSeparator: { $0.isWhitespace }).count
        stats = "\(words) words     ·     Markdown"
        ui.position.stringValue = stats
    }

    @objc func toggleVim() { setVim(!editor.vim) }

    func setVim(_ on: Bool) {
        reading(false)
        ui.vim.state = on ? .on : .off
        defaults.register(defaults: ["ApplePressAndHoldEnabled": !on])
        editor.vim = on
        treePrefix = ""
        if !proof { defaults.set(on, forKey: "vim") }
        if note != nil { window.makeFirstResponder(editor) }
    }
}
