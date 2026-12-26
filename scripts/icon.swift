import AppKit

// Render the faceted quartz mark at each Finder and Dock resolution.
func render(_ pixels: Int, named name: String) throws {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels,
                               bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                               colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    defer { NSGraphicsContext.restoreGraphicsState() }
    let context = NSGraphicsContext(bitmapImageRep: rep)!
    NSGraphicsContext.current = context
    let scale = CGFloat(pixels) / 1024
    context.cgContext.scaleBy(x: scale, y: scale)
    let tile = NSBezierPath(roundedRect: NSRect(x: 92, y: 92, width: 840, height: 840),
                            xRadius: 192, yRadius: 192)
    NSGradient(starting: NSColor(srgbRed: 0.04, green: 0.26, blue: 0.25, alpha: 1),
               ending: NSColor(srgbRed: 0.03, green: 0.66, blue: 0.53, alpha: 1))!.draw(in: tile, angle: 62)
    func facet(_ r: CGFloat, _ g: CGFloat, _ b: CGFloat, _ points: [(CGFloat, CGFloat)]) {
        let path = NSBezierPath()
        for (index, pair) in points.enumerated() {
            let p = NSPoint(x: pair.0, y: pair.1)
            if index == 0 { path.move(to: p) } else { path.line(to: p) }
        }
        path.close()
        NSColor(srgbRed: r, green: g, blue: b, alpha: 1).set()
        path.fill()
        path.stroke()
    }
    facet(0.95, 1, 0.96, [(512,816), (758,508), (512,211), (266,508)])
    facet(0.72, 0.96, 0.85, [(512,816), (758,508), (605,534)])
    facet(0.32, 0.78, 0.67, [(758,508), (512,211), (605,534)])
    facet(0.73, 0.93, 0.86, [(512,211), (266,508), (416,534)])
    facet(0.87, 1, 0.94, [(416,534), (605,534), (512,211)])
    let url = URL(fileURLWithPath: "build/Kuarsa.iconset/icon_\(name).png")
    try rep.representation(using: .png, properties: [:])!.write(to: url)
}

for size in [16, 32, 128, 256, 512] {
    try render(size, named: "\(size)x\(size)")
    try render(size * 2, named: "\(size)x\(size)@2x")
}
