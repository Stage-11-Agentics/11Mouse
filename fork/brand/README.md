# 11mouse brand files

These are Stage 11's own marks, not OpenLogi's. The mark is a mouse from above with its right
button held; its geometry and colours come from `../site/public/favicon.svg`.

- `11mouse.icon/`: default app icon (Icon Composer document).
- `11mouse-trackball.icon/`: alternate app icon, Stage 11's Trackball drawing
  (layer drawn by `../app-icon/trackball.swift`).
- `11mouse.png`, `11mouse.ico`: logo, 1024 px; Windows icon, 16 to 256 px.
- `tray-icon@2x.png`, `tray-icon-white@2x.png`: menu-bar and tray glyphs, 36 px. They live in
  `crates/openlogi-agent/assets/`, where the agent embeds them; copy them there after a redraw.
- `dmg-background.tiff`: disk image background, 760 x 480 pt at 1x and 2x.

Regenerate (needs JetBrains Mono installed), from the repository root:

    swiftc -O fork/brand/draw.swift -o /tmp/11mouse-draw && /tmp/11mouse-draw fork/brand
- `fonts/`: JetBrains Mono, shipped inside the app under its own licence (`fonts/OFL.txt`).
- `dmg-settings.py`: where the icons sit in the disk image window.
- `rename-strings.sh`: puts the name 11mouse back into the locale catalogs after a rebase.
