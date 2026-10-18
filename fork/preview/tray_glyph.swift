// The Datasheet Mono menu-bar mark: the Actions Ring keypad. Nine cells on a
// 16 pt grid (4 pt cells, 2 pt gaps); the centre cell is the cancel cell and
// stays an outline, the eight slots are filled. Drawn as a template image:
// black ink with alpha, 36x36 px at @2x (18 pt), which macOS tints for the bar.
import AppKit
let out = CommandLine.arguments[1]
let px = 36
let ctx = CGContext(data: nil, width: px, height: px, bitsPerComponent: 8, bytesPerRow: 0,
                    space: CGColorSpace(name: CGColorSpace.sRGB)!,
                    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
// 18 pt canvas, origin top-left, 2 px per pt.
ctx.translateBy(x: 0, y: CGFloat(px)); ctx.scaleBy(x: 2, y: -2)
let ink = CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 1)
ctx.setFillColor(ink); ctx.setStrokeColor(ink)
let cell: CGFloat = 4, gap: CGFloat = 2, grid = 3 * cell + 2 * gap   // 16
let origin = (18 - grid) / 2                                           // 1
for row in 0..<3 { for col in 0..<3 {
    let r = CGRect(x: origin + CGFloat(col) * (cell + gap), y: origin + CGFloat(row) * (cell + gap), width: cell, height: cell)
    if row == 1 && col == 1 { ctx.setLineWidth(1); ctx.stroke(r.insetBy(dx: 0.5, dy: 0.5)) } else { ctx.fill(r) }
} }
let png = NSBitmapImageRep(cgImage: ctx.makeImage()!).representation(using: .png, properties: [:])!
try! png.write(to: URL(fileURLWithPath: out))
