import AppKit

final class Picker: Surface, NSSearchFieldDelegate {
    let query = NSSearchField()
    let results = Browser(compact: false)
    let heading = label("", 12, .semibold, Ink.accent)
    let hint = label("↑ ↓  Choose      ↵  Open      esc  Close", 11, .medium, Ink.muted)
    var search: (String) -> Void = { _ in }
    var close: () -> Void = {}
    var kind = ""
    var generation = 0
    var pending: DispatchWorkItem?

    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
        layer?.cornerRadius = 13
        layer?.borderColor = NSColor.separatorColor.cgColor
        layer?.borderWidth = 1
        query.delegate = self
        query.font = .systemFont(ofSize: 17)
        query.focusRingType = .none
        [heading, query, results.pane, hint].forEach { addSubview($0) }
        isHidden = true
    }

    required init?(coder: NSCoder) { fatalError() }

    override func layout() {
        super.layout()
        let width = bounds.width
        heading.frame = NSRect(x: 22, y: 18, width: width-40, height: 18)
        query.frame = NSRect(x: 18, y: 45, width: width-36, height: 30)
        results.pane.frame = NSRect(x: 10, y: 86, width: width-20, height: bounds.height-128)
        hint.frame = NSRect(x: 22, y: bounds.height-31, width: width-44, height: 18)
    }

    func controlTextDidChange(_ obj: Notification) { search(query.stringValue) }

    func control(_ control: NSControl, textView: NSTextView,
                 doCommandBy selector: Selector) -> Bool {
        let token = NSApp.currentEvent?.token ?? ""
        if selector == #selector(NSResponder.cancelOperation(_:)) || token == "esc" {
            close()
        } else if selector == #selector(NSResponder.insertNewline(_:)) {
            if let row = results.current { results.activate(row) }
        } else if selector == #selector(NSResponder.moveDown(_:)) || ["ctrl-j","ctrl-n"].contains(token) {
            results.choose(results.selectedRow+1)
        } else if selector == #selector(NSResponder.moveUp(_:)) || ["ctrl-k","ctrl-p"].contains(token) {
            results.choose(results.selectedRow-1)
        } else { return false }
        return true
    }
}
