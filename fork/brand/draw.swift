// Draws every raster file in this directory from the geometry of the 11mouse mark
// (`fork/site/public/favicon.svg`): a mouse from above with its right button held.
//
//   swiftc -O fork/brand/draw.swift -o /tmp/11mouse-draw && /tmp/11mouse-draw fork/brand
//
// Offscreen CoreGraphics only: it opens no window. The disk-image wordmark needs
// JetBrains Mono installed, and `/usr/bin/tiffutil` joins the two TIFF sizes.
// `11mouse-trackball.icon` is not drawn here; `fork/app-icon/trackball.swift` draws its layer.
import AppKit
import ImageIO
import UniformTypeIdentifiers

guard CommandLine.arguments.count == 2 else {
    fputs("usage: draw <fork/brand directory>\n", stderr)
    exit(2)
}
let out = URL(fileURLWithPath: CommandLine.arguments[1])

let space = CGColorSpace(name: CGColorSpace.sRGB)!
func rgb(_ hex: Int) -> CGColor {
    CGColor(colorSpace: space, components: [
        CGFloat(hex >> 16 & 0xFF) / 255, CGFloat(hex >> 8 & 0xFF) / 255, CGFloat(hex & 0xFF) / 255, 1,
    ])!
}
let ink = rgb(0x111214), white = rgb(0xFFFFFF), black = rgb(0x000000), orange = rgb(0xFF4F1F)

/// A canvas with its origin top-left, one unit per pixel.
func canvas(_ width: Int, _ height: Int, opaque: Bool = false) -> CGContext {
    let alpha: CGImageAlphaInfo = opaque ? .noneSkipLast : .premultipliedLast
    let ctx = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
                        space: space, bitmapInfo: alpha.rawValue)!
    ctx.translateBy(x: 0, y: CGFloat(height))
    ctx.scaleBy(x: 1, y: -1)
    return ctx
}

// MARK: - The mark

/// The mouse as its outer edges and stroke weight, in pixels.
struct Mouse {
    var box: CGRect     // outer edge of the outline
    var stroke: CGFloat
    var seam: CGFloat   // y of the centre of the seam under the buttons

    /// The favicon's proportions, centred on (cx, cy): body 29.92 x 46.24, corner 14.28,
    /// seam 19.72 below the top, on the centre line of the stroke.
    static func scaled(_ unit: CGFloat, cx: CGFloat, cy: CGFloat, stroke: CGFloat = 3.6) -> Mouse {
        let w = 29.92 * unit, h = 46.24 * unit, s = stroke * unit
        return Mouse(box: CGRect(x: cx - (w + s) / 2, y: cy - (h + s) / 2, width: w + s, height: h + s),
                     stroke: s, seam: cy - h / 2 + 19.72 * unit)
    }

    func draw(_ ctx: CGContext, line: CGColor, held: CGColor) {
        let mid = box.insetBy(dx: stroke / 2, dy: stroke / 2)
        let r = mid.width * 14.28 / 29.92
        let body = CGPath(roundedRect: mid, cornerWidth: r, cornerHeight: r, transform: nil)
        // The held right button: the body's top right quarter.
        ctx.saveGState()
        ctx.addPath(body)
        ctx.clip()
        ctx.setFillColor(held)
        ctx.fill(CGRect(x: mid.midX, y: mid.minY, width: mid.width / 2, height: seam - mid.minY))
        ctx.restoreGState()

        ctx.setStrokeColor(line)
        ctx.setLineWidth(stroke)
        ctx.addPath(body)
        ctx.strokePath()
        ctx.move(to: CGPoint(x: mid.minX, y: seam))
        ctx.addLine(to: CGPoint(x: mid.maxX, y: seam))
        ctx.move(to: CGPoint(x: mid.midX, y: mid.minY))
        ctx.addLine(to: CGPoint(x: mid.midX, y: seam))
        ctx.strokePath()
    }
}

/// The app icon's mark on a 1024 px sheet. A little larger and heavier than the
/// favicon's, so it holds up when macOS scales the one layer down to 16 px.
func appMouse(_ side: CGFloat) -> Mouse {
    .scaled(13 * side / 1024, cx: side / 2, cy: side / 2, stroke: 4)
}

/// Small sizes are set on whole pixels by hand: (width, height, stroke, seam centre below the top). Widths are
/// chosen so that the split line, too, lands on whole pixels.
let hinted: [Int: (CGFloat, CGFloat, CGFloat, CGFloat)] = [
    16: (11, 14, 1, 5.5),
    24: (14, 20, 2, 9),
    32: (18, 26, 2, 12),
    48: (27, 38, 3, 17.5),
]

/// The rounded-square logo at `px`, corners transparent.
func logo(_ px: Int) -> CGImage {
    let ctx = canvas(px, px), side = CGFloat(px)
    ctx.setFillColor(ink)
    ctx.addPath(CGPath(roundedRect: CGRect(x: 0, y: 0, width: side, height: side),
                       cornerWidth: side * 0.2237, cornerHeight: side * 0.2237, transform: nil))
    ctx.fillPath()
    var mouse = appMouse(side)
    if let (w, h, s, seam) = hinted[px] {
        let box = CGRect(x: ((side - w) / 2).rounded(.up), y: (side - h) / 2, width: w, height: h)
        mouse = Mouse(box: box, stroke: s, seam: box.minY + seam)
    }
    mouse.draw(ctx, line: white, held: orange)
    return ctx.makeImage()!
}

/// The Icon Composer layer: the mark alone, on clear.
func layer() -> CGImage {
    let ctx = canvas(1024, 1024)
    appMouse(1024).draw(ctx, line: white, held: orange)
    return ctx.makeImage()!
}

/// The 36 px (18 pt @2x) tray glyph in one colour. A template cannot carry orange,
/// so the held button is a filled cell.
func glyph(_ colour: CGColor) -> CGImage {
    let ctx = canvas(36, 36)
    Mouse(box: CGRect(x: 7, y: 2, width: 22, height: 32), stroke: 2, seam: 15)
        .draw(ctx, line: colour, held: colour)
    return ctx.makeImage()!
}

// MARK: - The disk image

/// 760 x 480 pt. `xtask/src/commands/macos/dmg.rs` puts the 128 pt app icon at (212, 250)
/// and the Applications folder at (548, 250); Finder draws both, and their labels.
func background(scale: CGFloat) -> CGImage {
    let ctx = canvas(Int(760 * scale), Int(480 * scale), opaque: true)
    ctx.scaleBy(x: scale, y: scale)
    ctx.setFillColor(white)
    ctx.fill(CGRect(x: 0, y: 0, width: 760, height: 480))

    func centred(_ text: String, _ font: NSFont, baseline: CGFloat) {
        let line = CTLineCreateWithAttributedString(NSAttributedString(
            string: text, attributes: [.font: font, .foregroundColor: NSColor(cgColor: ink)!]))
        let width = CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil))
        ctx.textMatrix = CGAffineTransform(scaleX: 1, y: -1)
        ctx.textPosition = CGPoint(x: 380 - width / 2, y: baseline)
        CTLineDraw(line, ctx)
    }
    guard let mono = NSFont(name: "JetBrainsMono-SemiBold", size: 40) else {
        fputs("draw: JetBrains Mono SemiBold is not installed\n", stderr)
        exit(1)
    }
    centred("11mouse", mono, baseline: 104)
    centred("Drag 11mouse to Applications, then open it.", .systemFont(ofSize: 15), baseline: 410)

    // The arrow: a 2 pt orange rule and a square-cut head, clear of both icons.
    ctx.setFillColor(orange)
    ctx.fill(CGRect(x: 318, y: 249, width: 116, height: 2))
    ctx.move(to: CGPoint(x: 446, y: 250))
    ctx.addLine(to: CGPoint(x: 430, y: 242))
    ctx.addLine(to: CGPoint(x: 430, y: 258))
    ctx.closePath()
    ctx.fillPath()
    return ctx.makeImage()!
}

// MARK: - Files

/// PNG bytes with every chunk that is not the picture itself removed.
func png(_ image: CGImage, dpi: Int? = nil) -> Data {
    let raw = NSMutableData()
    let dest = CGImageDestinationCreateWithData(raw, UTType.png.identifier as CFString, 1, nil)!
    let properties = dpi.map { [kCGImagePropertyDPIWidth: $0, kCGImagePropertyDPIHeight: $0] as CFDictionary }
    CGImageDestinationAddImage(dest, image, properties)
    precondition(CGImageDestinationFinalize(dest))
    let bytes = [UInt8](raw as Data)
    var keep: Set<String> = ["IHDR", "sRGB", "IDAT", "IEND"]
    if dpi != nil { keep.insert("pHYs") }
    var result = Data(bytes[0..<8]), at = 8
    while at < bytes.count {
        let length = bytes[at..<at + 4].reduce(0) { $0 << 8 | Int($1) }
        let end = at + 12 + length
        if keep.contains(String(decoding: bytes[at + 4..<at + 8], as: UTF8.self)) {
            result.append(contentsOf: bytes[at..<end])
        }
        at = end
    }
    return result
}

/// A Windows icon holding one PNG per size.
func ico(_ sizes: [Int]) -> Data {
    let images = sizes.map { png(logo($0)) }
    var head = Data(), offset = 6 + 16 * sizes.count
    func put(_ value: Int, _ count: Int) {
        for i in 0..<count { head.append(UInt8(value >> (8 * i) & 0xFF)) }
    }
    put(0, 2); put(1, 2); put(sizes.count, 2)
    for (size, data) in zip(sizes, images) {
        put(size % 256, 1); put(size % 256, 1); put(0, 1); put(0, 1)
        put(1, 2); put(32, 2); put(data.count, 4); put(offset, 4)
        offset += data.count
    }
    return images.reduce(head, +)
}

/// `tiffutil` signs each image with its own name; drop that tag (305, Software).
func unsigned(_ tiff: Data) -> Data {
    var bytes = [UInt8](tiff)
    let little = bytes[0] == 0x49
    func read(_ at: Int, _ count: Int) -> Int {
        (0..<count).reduce(0) { $0 | Int(bytes[at + $1]) << (8 * (little ? $1 : count - 1 - $1)) }
    }
    var ifd = read(4, 4)
    while ifd != 0 {
        let count = read(ifd, 2), end = ifd + 2 + 12 * count
        if let tag = (0..<count).map({ ifd + 2 + 12 * $0 }).first(where: { read($0, 2) == 305 }) {
            let length = read(tag + 4, 4), value = read(tag + 8, 4)
            if length > 4 { bytes.replaceSubrange(value..<value + length, with: repeatElement(0, count: length)) }
            // Close the gap over the entry, the next-IFD pointer moving with the rest.
            bytes.replaceSubrange(tag..<end + 4, with: bytes[tag + 12..<end + 4] + repeatElement(0, count: 12))
            bytes[ifd] = UInt8((count - 1) >> (little ? 0 : 8) & 0xFF)
            bytes[ifd + 1] = UInt8((count - 1) >> (little ? 8 : 0) & 0xFF)
            ifd = read(end - 12, 4)
        } else {
            ifd = read(end, 4)
        }
    }
    return Data(bytes)
}

func write(_ data: Data, _ name: String) {
    try! data.write(to: out.appendingPathComponent(name))
}

write(png(layer()), "11mouse.icon/Assets/Mouse.png")
write(png(logo(1024)), "11mouse.png")
write(ico([16, 24, 32, 48, 64, 128, 256]), "11mouse.ico")
write(png(glyph(black)), "tray-icon@2x.png")
write(png(glyph(white)), "tray-icon-white@2x.png")

let work = FileManager.default.temporaryDirectory.appendingPathComponent("11mouse-dmg-\(getpid())")
try! FileManager.default.createDirectory(at: work, withIntermediateDirectories: true)
let one = work.appendingPathComponent("bg.png"), two = work.appendingPathComponent("bg@2x.png")
try! png(background(scale: 1), dpi: 72).write(to: one)
try! png(background(scale: 2), dpi: 144).write(to: two)
let tiffutil = try! Process.run(URL(fileURLWithPath: "/usr/bin/tiffutil"), arguments: [
    "-cathidpicheck", one.path, two.path,
    "-out", out.appendingPathComponent("dmg-background.tiff").path,
])
tiffutil.waitUntilExit()
try? FileManager.default.removeItem(at: work)
guard tiffutil.terminationStatus == 0 else { exit(tiffutil.terminationStatus) }
write(unsigned(try! Data(contentsOf: out.appendingPathComponent("dmg-background.tiff"))), "dmg-background.tiff")
