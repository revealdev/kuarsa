import AppKit

extension App {
    func focusTree() {
        ui.sidebar.isHidden = false
        ui.needsLayout = true
        treePrefix = ""
        if editor.vim { ui.mode.stringValue = "TREE" }
        window.makeFirstResponder(files)
    }

    func activate(_ row: Row) {
        guard !busy else { return }
        if row.folder {
            if !tree.expanded.insert(row.path).inserted { tree.expanded.remove(row.path) }
            files.display(tree.visible(), selecting: row.path)
            focusTree()
        } else { select(row.path) }
    }

    func treeKey(_ key: String) -> Bool {
        if busy { return true }
        if editor.vim {
            let previous = treePrefix
            treePrefix = ""
            if previous == "g", key == "g" { files.choose(0); return true }
            if previous == " " {
                if key == "f" || key == "w" { treePrefix = " " + key; return true }
                if key == "/" { run("search"); return true }
                if key == "e" { run("editor"); return true }
            }
            if previous == " f" {
                if key == "f" { run("files") }
                if key == "n" { run("new") }
                return true
            }
            if previous == " w", key == "l" { run("editor"); return true }
            switch key {
            case "g", " ": treePrefix = key; return true
            case "G": files.choose(files.rows.count-1); return true
            case "j": files.choose(files.selectedRow+1); return true
            case "k": files.choose(files.selectedRow-1); return true
            case "a": run("new"); return true
            case "/": run("files"); return true
            case "ctrl-l": run("editor"); return true
            default: break
            }
        }
        if key == "esc" { run("editor"); return true }
        guard let row = files.current else { return false }
        if key == "enter" { activate(row); return true }
        if key == "left" || (editor.vim && key == "h") {
            if row.folder && tree.expanded.contains(row.path) { activate(row) }
            else if let parent = files.rows.firstIndex(where: { $0.path == row.path.parentPath }) {
                files.choose(parent)
            }
            return true
        }
        if key == "right" || (editor.vim && key == "l") {
            if row.folder && tree.expanded.contains(row.path) {
                let index = files.selectedRow+1
                if index < files.rows.count && files.rows[index].depth > row.depth { files.choose(index) }
            } else { activate(row) }
            return true
        }
        return false
    }

    func present(_ kind: String) {
        guard root != nil, save() else { return }
        picker.kind = kind
        picker.heading.stringValue = ["search":"SEARCH VAULT", "files":"QUICK OPEN", "links":"BACKLINKS"][kind] ?? ""
        picker.query.placeholderString = kind == "search" ? "Find text across all notes" : "Filter by note name"
        picker.query.stringValue = ""
        picker.isHidden = false
        ui.shade.isHidden = false
        window.makeFirstResponder(picker.query)
        query("")
    }

    func dismiss() {
        picker.pending?.cancel()
        picker.generation += 1
        picker.isHidden = true
        ui.shade.isHidden = true
        if note != nil { editor.resetMode(); window.makeFirstResponder(editor) }
        else { focusTree() }
    }

    func query(_ text: String) {
        picker.pending?.cancel()
        picker.generation += 1
        let generation = picker.generation, kind = picker.kind, path = note ?? ""
        picker.results.query = text.trimmingCharacters(in: .whitespacesAndNewlines)
        picker.results.display([])
        picker.hint.stringValue = "Searching…"
        let item = DispatchWorkItem {
            let result = Result { () throws -> [Row] in
                if kind == "links" {
                    let links = try Core.call("links", ["path": path])["paths"] as? [String] ?? []
                    return links.filter { text.isEmpty || $0.localizedCaseInsensitiveContains(text) }
                        .map { Row(path: $0, icon: "link", title: $0.stem, detail: $0) }
                }
                let data = try Core.call("search", ["query": text, "content": kind == "search"])
                return (data["hits"] as? [Object] ?? []).compactMap { hit -> Row? in
                    guard let name = hit["path"] as? String else { return nil }
                    let line = hit["line"] as? Int ?? 0
                    return Row(path: name, icon: line > 0 ? "text.alignleft" : "doc.text",
                               title: line > 0 ? "\(name)  ·  \(line)" : name.stem,
                               detail: line > 0 ? hit["excerpt"] as? String ?? "" : name, line: line)
                }
            }
            DispatchQueue.main.async {
                guard generation == self.picker.generation else { return }
                do {
                    let rows = try result.get()
                    self.picker.results.display(rows)
                    self.picker.hint.stringValue = rows.isEmpty ? "No matches" :
                        "↑ ↓  Choose      ↵  Open      esc  Close"
                } catch { self.report(error) }
            }
        }
        picker.pending = item
        Core.io.asyncAfter(deadline: .now() + (text.isEmpty ? 0 : 0.035), execute: item)
    }

    func follow(_ raw: String) {
        guard let path = note, save() else { return }
        do {
            let result = try Core.io.sync { try Core.call("resolve", ["path": path, "target": raw]) }
            if let target = result["path"] as? String { select(target) }
            else {
                let name = String(raw.prefix { $0 != "#" && $0 != "|" })
                create(folder: false, proposed: name)
            }
        } catch { report(error) }
    }

    func find(backward: Bool) {
        guard !findQuery.isEmpty else { return }
        let text = editor.string as NSString
        let sel = editor.selectedRange()
        let start = backward ? 0 : NSMaxRange(sel)
        let length = backward ? sel.location : text.length-start
        let options: NSString.CompareOptions = backward ? [.backwards,.caseInsensitive] : [.caseInsensitive]
        var match = text.range(of: findQuery, options: options, range: NSRange(location: start, length: length))
        if match.location == NSNotFound { match = text.range(of: findQuery, options: options) }
        if match.location == NSNotFound { NSSound.beep(); return }
        editor.move(to: match)
    }
}
