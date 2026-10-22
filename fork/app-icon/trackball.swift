// The Trackball icon's mark: a ball in its socket, in a square housing over two
// button cells, on the same 18-unit grid as the menu-bar keypad
// (`fork/preview/tray_glyph.swift`).
//   trackball <out.png> layer   1024 px Icon Composer layer, white ink on clear
//   trackball <out.png> glyph   36 px menu-bar template (18 pt @2x), black ink
// The layer sits on the document's dark sheet fill (#111214) in
// design/icon/openlogi-trackball.icon.
import AppKit
let args = CommandLine.arguments
let out = args[1], mode = args[2]
let glyph = mode == "glyph"
let px = glyph ? 36 : 1024
let unit: CGFloat = glyph ? 2 : 34                   // px per grid unit
let offset = (CGFloat(px) - 18 * unit) / 2
let ctx = CGContext(data: nil, width: px, height: px, bitsPerComponent: 8, bytesPerRow: 0,
                    space: CGColorSpace(name: CGColorSpace.sRGB)!,
                    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
// Origin top-left, one grid unit per point.
ctx.translateBy(x: offset, y: CGFloat(px) - offset); ctx.scaleBy(x: unit, y: -unit)
let ink = glyph ? CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 1)
                : CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1)
ctx.setFillColor(ink); ctx.setStrokeColor(ink)
let edge: CGFloat = glyph ? 1 : 1.25
ctx.setLineWidth(edge)
ctx.stroke(CGRect(x: 1, y: 1, width: 16, height: 16).insetBy(dx: edge / 2, dy: edge / 2))
// The ball, and the socket ring it sits in.
let ball: CGFloat = 2.6, socket: CGFloat = 4.2, cy: CGFloat = 7
ctx.fillEllipse(in: CGRect(x: 9 - ball, y: cy - ball, width: 2 * ball, height: 2 * ball))
ctx.strokeEllipse(in: CGRect(x: 9 - socket, y: cy - socket, width: 2 * socket, height: 2 * socket))
ctx.fill(CGRect(x: 3.5, y: 12.5, width: 5, height: 2.5))
ctx.fill(CGRect(x: 9.5, y: 12.5, width: 5, height: 2.5))
let png = NSBitmapImageRep(cgImage: ctx.makeImage()!).representation(using: .png, properties: [:])!
try! png.write(to: URL(fileURLWithPath: out))
