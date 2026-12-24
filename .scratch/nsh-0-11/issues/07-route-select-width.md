# SSH route Select: popup width

Status: resolved

NSH 0.11 sizes Select popups to their widest item, and lists now honor a given width. Open the route picker (`src/devices/settings/route.rs`, `select()`) with a long host name and see that the popup fits the dialog. `popup_class("w-0")` gives the trigger's width back.

## Comments

2026-12-24: Checked by the user in the app: OK.
