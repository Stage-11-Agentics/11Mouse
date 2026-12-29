"""Lay out the 11mouse disk image's window: dmg-layout.py <volume> <background>.

Writes the Finder settings file on a mounted, writable volume. Run by
`cargo xtask macos dmg`, which pins the two libraries. Written here rather than
by `dmgbuild` because that also records the background as a bookmark (`pBBk`),
and Finder on macOS 26 then draws no background at all.
"""

import sys

from ds_store import DSStore
from mac_alias import Alias

volume, background = sys.argv[1:]

with DSStore.open(f"{volume}/.DS_Store", "w+") as store:
    window = store["."]
    window["vSrn"] = ("long", 1)
    window["bwsp"] = {
        # The painted background is 760 x 480 pt.
        "WindowBounds": "{{240, 120}, {760, 480}}",
        "ContainerShowSidebar": False,
        "ShowPathbar": False,
        "ShowSidebar": False,
        "ShowStatusBar": False,
        "ShowTabView": False,
        "ShowToolbar": False,
        "SidebarWidth": 0,
    }
    window["icvp"] = {
        "viewOptionsVersion": 1,
        "arrangeBy": "none",
        "backgroundType": 2,
        "backgroundImageAlias": Alias.for_file(f"{volume}/{background}").to_bytes(),
        "backgroundColorRed": 1.0,
        "backgroundColorGreen": 1.0,
        "backgroundColorBlue": 1.0,
        "gridOffsetX": 0.0,
        "gridOffsetY": 0.0,
        "gridSpacing": 100.0,
        "iconSize": 128.0,
        "textSize": 13.0,
        "labelOnBottom": True,
        "showIconPreview": True,
        "showItemInfo": False,
    }
    # Icon centres, from the window's top left.
    store["11mouse.app"]["Iloc"] = (212, 250)
    store["Applications"]["Iloc"] = (548, 250)
