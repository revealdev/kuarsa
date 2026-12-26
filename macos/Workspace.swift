import AppKit

final class Workspace: Surface {
    let sidebar = Surface()
    let vault = Button("Kuarsa", "diamond.fill", "Open a folder as a vault  ⌘O")
    let newNote = Button("", "square.and.pencil", "New note  ⌘N")
    let newFolder = Button("", "folder.badge.plus", "New folder  ⇧⌘N")
    let browse = Button(" Quick open", "doc.text.magnifyingglass", "Find a note  ⌘P")
    let search = Button(" Search vault", "magnifyingglass", "Search vault  ⇧⌘F")
    let section = label("NOTES", 11, .bold, Ink.muted)
    let files = Browser(compact: true)
    let toggle = Button("", "sidebar.left", "Toggle sidebar  ⌘\\")
    let back = Button("", "chevron.left", "Back  ⌘[")
    let forward = Button("", "chevron.right", "Forward  ⌘]")
    let title = label("", 13, .medium)
    let read = Button("", "book", "Toggle reading view  ⌘E")
    let readPane = NSScrollView()
    let reader = Reader(frame: .init(x: 0, y: 0, width: 600, height: 600))
    let links = Button("", "link", "Backlinks  ⇧⌘B")
    let help = Button("", "questionmark.circle", "Keyboard shortcuts  ⌘/")
    let editor = Editor(frame: .init(x: 0, y: 0, width: 600, height: 600))
    let scroll = NSScrollView()
    let empty = label("Create a note with ⌘N or open a folder with ⌘O", 16, .medium, Ink.muted)
    let separator = NSBox()
    let mode = label("", 11, .bold, Ink.accent)
    let position = label("", 11.5, .medium, Ink.muted)
    let state = label("", 11.5, .medium, Ink.muted)
    let vim = NSButton(checkboxWithTitle: "Vim mode", target: nil, action: nil)
    let shade = Surface()
    let picker = Picker(frame: .zero)

    override init(frame: NSRect) {
        super.init(frame: frame)
        sidebar.fill = Ink.sidebar
        vault.font = .systemFont(ofSize: 15, weight: .bold)
        vault.contentTintColor = Ink.accent
        title.alignment = .center
        state.alignment = .right
        empty.alignment = .center
        vim.font = .systemFont(ofSize: 12, weight: .medium)
        vim.contentTintColor = Ink.accent
        files.setAccessibilityLabel("Vault folders and notes")
        scroll.hasVerticalScroller = true
        scroll.drawsBackground = false
        editor.configure()
        scroll.documentView = editor
        readPane.isHidden = true
        readPane.hasVerticalScroller = true
        readPane.drawsBackground = false
        readPane.documentView = reader
        separator.boxType = .separator
        shade.fill = NSColor.black.withAlphaComponent(0.18)
        shade.isHidden = true
        [vault, newNote, newFolder, browse, search, section, files.pane, vim].forEach { sidebar.addSubview($0) }
        [sidebar, toggle, back, forward, title, read, links, help, scroll, readPane, empty, separator, mode,
         position, state, shade, picker].forEach { addSubview($0) }
    }

    required init?(coder: NSCoder) { fatalError() }

    override func layout() {
        super.layout()
        let h = bounds.height, w = bounds.width
        let x: CGFloat = sidebar.isHidden ? 0 : 244
        sidebar.frame = NSRect(x: 0, y: 0, width: 244, height: h)
        vault.frame = NSRect(x: 17, y: 12, width: 150, height: 30)
        newFolder.frame = NSRect(x: 172, y: 12, width: 28, height: 30)
        newNote.frame = NSRect(x: 205, y: 12, width: 28, height: 30)
        browse.frame = NSRect(x: 20, y: 57, width: 206, height: 28)
        search.frame = NSRect(x: 20, y: 88, width: 206, height: 28)
        section.frame = NSRect(x: 22, y: 140, width: 196, height: 18)
        files.pane.frame = NSRect(x: 7, y: 166, width: 230, height: h-217)
        vim.frame = NSRect(x: 20, y: h-36, width: 180, height: 23)
        toggle.frame = NSRect(x: x+12, y: 12, width: 32, height: 30)
        back.frame = NSRect(x: x+54, y: 12, width: 28, height: 30)
        forward.frame = NSRect(x: x+84, y: 12, width: 28, height: 30)
        title.frame = NSRect(x: x+120, y: 19, width: w-x-240, height: 22)
        read.frame = NSRect(x: w-120, y: 12, width: 30, height: 30)
        links.frame = NSRect(x: w-83, y: 12, width: 30, height: 30)
        help.frame = NSRect(x: w-46, y: 12, width: 30, height: 30)
        let inset = max(15, (w-x-760)/2)
        scroll.frame = NSRect(x: x+inset, y: 54, width: w-x-2*inset, height: h-94)
        readPane.frame = scroll.frame
        // A text view attached before the first window layout can inherit
        // its initial document width. Reflow to the actual clip view instead.
        for (pane, text) in [(scroll, editor as NSTextView), (readPane, reader as NSTextView)] {
            let available = pane.contentSize.width
            if available > 0 && text.frame.width != available {
                text.setFrameSize(NSSize(width: available, height: text.frame.height))
            }
        }
        empty.frame = NSRect(x: x, y: h/2-16, width: w-x, height: 32)
        separator.frame = NSRect(x: x+16, y: h-40, width: w-x-32, height: 1)
        mode.frame = NSRect(x: x+23, y: h-28, width: 132, height: 18)
        position.frame = NSRect(x: x+158, y: h-28, width: w-x-300, height: 18)
        state.frame = NSRect(x: w-150, y: h-28, width: 128, height: 18)
        shade.frame = bounds
        let width = min(w-60, 610)
        picker.frame = NSRect(x: (w-width)/2, y: h*0.13, width: width, height: min(480, h*0.75))
    }
}
