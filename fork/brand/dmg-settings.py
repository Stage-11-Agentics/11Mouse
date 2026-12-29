# The 11mouse disk image, for `dmgbuild` (run by `cargo xtask macos dmg`).
# The coordinates match the painted 760 x 480 pt background, origin top left.
app = defines["app"]  # noqa: F821 (dmgbuild provides `defines`)

files = [app]
symlinks = {"Applications": "/Applications"}
hide_extension = ["11mouse.app"]
icon_locations = {"11mouse.app": (212, 250), "Applications": (548, 250)}

background = defines["background"]  # noqa: F821
window_rect = ((240, 120), (760, 480))
default_view = "icon-view"
icon_size = 128
text_size = 13

# LZMA: smaller than the default, and readable since macOS 10.15.
format = "ULMO"
