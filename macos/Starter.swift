import Foundation

extension App {
    func starter() throws -> URL {
        let manager = FileManager.default
        let base = proof ? manager.temporaryDirectory.appendingPathComponent(UUID().uuidString)
            : manager.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("Kuarsa")
        let url = base.appendingPathComponent("Field Notes")
        guard !manager.fileExists(atPath: url.path) else { return url }
        let notes = [
            "Welcome.md": """
            # A place for field notes
            This is your first vault. Every note is a plain Markdown file on your Mac.
            Start here, or press ⌘O to open a folder of your own.

            ## Follow a thread
            A note can be the start of a trail. Command-click [[Tide pools]] to visit
            the coast, then follow the links back to [[The field kit]].

            ## Make it yours
            - Press ⌘N to write a note. Kuarsa saves as you type.
            - Use ⌘P to jump by name or ⇧⌘F to search inside every note.
            - Link two ideas by putting a note name in double brackets.

            ## At home in Vim
            Turn on Vim mode below the tree. Try `Space f f` for files, `Space /`
            for full text, and `Space e` to move into the sidebar.

            > Press ⌘/ for the keyboard guide.
            """,
            "Journal/Tide pools.md": "# Tide pools\n\nLook for ochre sea stars at low tide. Pack [[The field kit]].\n\n[[Welcome]]",
            "Journal/First light.md": "# First light\n\nSketch the headland before the fog arrives.",
            "Resources/The field kit.md": "# The field kit\n\n- Waterproof pencil\n- Hand lens\n- Tide table\n\nNext walk · [[Tide pools]]",
            "Reading list.md": "# Reading list\n\nThe Sea Around Us — Rachel Carson\n\n[[Welcome]]"
        ]
        for (name, body) in notes {
            let file = url.appendingPathComponent(name)
            try manager.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
            try body.write(to: file, atomically: true, encoding: .utf8)
        }
        return url
    }
}
