import AppKit

// Both the tree and the switcher use native, recyclable table rows.
struct Row {
    var path: String
    var icon: String
    var title: String
    var detail = ""
    var depth = 0
    var folder = false
    var line = 0
}

private final class Highlight: NSTableRowView {
    override func drawSelection(in dirtyRect: NSRect) {
        Ink.selection.setFill()
        NSBezierPath(roundedRect: bounds.insetBy(dx: 3, dy: 1), xRadius: 7, yRadius: 7).fill()
    }
}

private final class Cell: NSView {
    let symbol = NSImageView()
    let title = label("")
    let detail = label("", 11.5, .regular, Ink.muted)
    var indent: CGFloat = 0
    override init(frame: NSRect) {
        super.init(frame: frame)
        [symbol, title, detail].forEach { addSubview($0) }
    }
    required init?(coder: NSCoder) { fatalError() }
    override func layout() {
        super.layout()
        let x = 14 + indent
        symbol.frame = NSRect(x: x, y: bounds.midY-9, width: 18, height: 18)
        let width = max(0, bounds.width-x-34)
        title.frame = NSRect(x: x+26, y: bounds.midY-(detail.isHidden ? 9 : 1), width: width, height: 18)
        detail.frame = NSRect(x: x+26, y: bounds.midY-18, width: width, height: 16)
    }
}

final class Browser: NSTableView, NSTableViewDelegate, NSTableViewDataSource {
    var rows = [Row]()
    var query = ""
    var handle: (String) -> Bool = { _ in false }
    var activate: (Row) -> Void = { _ in }
    var current: Row? { rows.indices.contains(selectedRow) ? rows[selectedRow] : nil }
    let pane = NSScrollView()

    init(compact: Bool) {
        super.init(frame: .zero)
        headerView = nil
        style = .plain
        backgroundColor = .clear
        rowHeight = compact ? 31 : 50
        intercellSpacing = .zero
        focusRingType = .none
        columnAutoresizingStyle = .uniformColumnAutoresizingStyle
        let column = NSTableColumn(identifier: .init("note"))
        column.resizingMask = .autoresizingMask
        addTableColumn(column)
        dataSource = self
        delegate = self
        target = self
        action = #selector(clickedRowAction)
        pane.hasVerticalScroller = true
        pane.drawsBackground = false
        pane.documentView = self
    }
    required init?(coder: NSCoder) { fatalError() }

    func display(_ items: [Row], selecting path: String? = nil) {
        rows = items
        reloadData()
        choose(items.firstIndex { $0.path == path } ?? 0)
    }

    func choose(_ index: Int) {
        guard !rows.isEmpty else { deselectAll(nil); return }
        let next = max(0, min(rows.count - 1, index))
        selectRowIndexes(IndexSet(integer: next), byExtendingSelection: false)
        scrollRowToVisible(next)
    }

    @objc private func clickedRowAction() {
        if clickedRow >= 0, let row = current { activate(row) }
    }

    override func keyDown(with event: NSEvent) {
        if !handle(event.token) { super.keyDown(with: event) }
    }

    func numberOfRows(in tableView: NSTableView) -> Int { rows.count }
    func tableView(_ tableView: NSTableView, rowViewForRow row: Int) -> NSTableRowView? {
        Highlight()
    }

    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row index: Int) -> NSView? {
        let id = NSUserInterfaceItemIdentifier("row")
        let cell = makeView(withIdentifier: id, owner: nil) as? Cell ?? Cell(frame: .zero)
        let row = rows[index]
        cell.identifier = id
        cell.indent = CGFloat(row.depth) * 15
        cell.symbol.image = NSImage(systemSymbolName: row.icon, accessibilityDescription: nil)
        cell.symbol.contentTintColor = row.folder ? Ink.accent : Ink.muted
        cell.title.stringValue = row.title
        cell.title.font = .systemFont(ofSize: 13, weight: row.folder ? .medium : .regular)
        cell.detail.isHidden = row.detail.isEmpty
        let detail = NSMutableAttributedString(string: row.detail, attributes: [
            .font: NSFont.systemFont(ofSize: 11.5), .foregroundColor: Ink.muted
        ])
        if !query.isEmpty {
            let range = (row.detail as NSString).range(of: query, options: .caseInsensitive)
            if range.location != NSNotFound {
                detail.addAttributes([.font: NSFont.boldSystemFont(ofSize: 11.5),
                                      .foregroundColor: Ink.accent], range: range)
            }
        }
        cell.detail.attributedStringValue = detail
        cell.needsLayout = true
        return cell
    }
}

struct Tree {
    private var children = [String: [Row]]()
    var expanded = Set<String>()

    mutating func load(_ listing: Object) {
        children.removeAll(keepingCapacity: true)
        for folder in listing["folders"] as? [String] ?? [] {
            children[folder.parentPath, default: []].append(
                Row(path: folder, icon: "folder", title: folder.leaf, folder: true))
        }
        for path in listing["notes"] as? [String] ?? [] {
            children[path.parentPath, default: []].append(
                Row(path: path, icon: "doc.text", title: path.stem))
        }
    }

    mutating func reveal(_ path: String) {
        var parent = path.parentPath
        while !parent.isEmpty {
            expanded.insert(parent)
            parent = parent.parentPath
        }
    }

    func visible() -> [Row] {
        var result = [Row]()
        func visit(_ parent: String, _ depth: Int) {
            for var row in children[parent] ?? [] {
                row.depth = depth
                let open = row.folder && expanded.contains(row.path)
                if open { row.icon = "folder.fill" }
                result.append(row)
                if open { visit(row.path, depth+1) }
            }
        }
        visit("", 0)
        return result
    }
}
