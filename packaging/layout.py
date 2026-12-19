import os

files = [os.path.abspath("src-tauri/target/release/bundle/macos/PrismDisplay.app")]
symlinks = {"Applications": "/Applications"}
icon_locations = {"PrismDisplay.app": (153, 167), "Applications": (507, 167)}
background = os.path.abspath("packaging/install.png")
window_rect = ((160, 140), (660, 360))
icon_size = 128
text_size = 14
show_toolbar = False
show_status_bar = False
show_sidebar = False
default_view = "icon-view"
format = "UDZO"
