// windows.swift: enumerate displays and the on-screen windows of a process, as JSON lines.
// Usage: windows displays | windows pid <pid>
import AppKit
import CoreGraphics

let args = CommandLine.arguments
func displays() -> [[String: Any]] {
    var count: UInt32 = 0
    CGGetActiveDisplayList(0, nil, &count)
    var ids = [CGDirectDisplayID](repeating: 0, count: Int(count))
    CGGetActiveDisplayList(count, &ids, &count)
    return ids.map { id in
        let b = CGDisplayBounds(id)
        return ["id": Int(id), "main": CGDisplayIsMain(id) != 0, "builtin": CGDisplayIsBuiltin(id) != 0,
                "x": Int(b.origin.x), "y": Int(b.origin.y), "w": Int(b.size.width), "h": Int(b.size.height)]
    }
}
func json(_ v: Any) -> String {
    let d = try! JSONSerialization.data(withJSONObject: v, options: [.sortedKeys])
    return String(data: d, encoding: .utf8)!
}
if args.count >= 2 && args[1] == "displays" {
    for d in displays() { print(json(d)) }
} else if args.count >= 3 && args[1] == "pid", let pid = Int(args[2]) {
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as! [[String: Any]]
    let ds = displays()
    for w in list where (w[kCGWindowOwnerPID as String] as? Int) == pid {
        let b = w[kCGWindowBounds as String] as! [String: CGFloat]
        let cx = b["X"]! + b["Width"]! / 2, cy = b["Y"]! + b["Height"]! / 2
        let on = ds.first { d in
            let x = CGFloat(d["x"] as! Int), y = CGFloat(d["y"] as! Int), ww = CGFloat(d["w"] as! Int), hh = CGFloat(d["h"] as! Int)
            return cx >= x && cx < x + ww && cy >= y && cy < y + hh
        }
        print(json(["id": w[kCGWindowNumber as String] as! Int, "name": (w[kCGWindowName as String] as? String) ?? "",
                    "layer": w[kCGWindowLayer as String] as! Int, "x": Int(b["X"]!), "y": Int(b["Y"]!),
                    "w": Int(b["Width"]!), "h": Int(b["Height"]!), "display": (on?["id"] as? Int) ?? -1,
                    "display_builtin": (on?["builtin"] as? Bool) ?? false]))
    }
} else {
    print("usage: windows displays | windows pid <pid>"); exit(2)
}
