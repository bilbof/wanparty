# How the disk image's window looks. Read by dmgbuild, from build.sh.
files = [defines["app"]]
symlinks = {"Applications": "/Applications"}
icon = defines["icon"]
background = defines["art"]
format = "UDZO"
window_rect = ((240, 200), (660, 468))  # the picture is 660 x 440, plus the title bar
default_view = "icon-view"
show_status_bar = show_tab_view = show_toolbar = show_pathbar = show_sidebar = False
icon_size = 120
text_size = 13
icon_locations = {"WAN Party.app": (165, 215), "Applications": (495, 215)}
