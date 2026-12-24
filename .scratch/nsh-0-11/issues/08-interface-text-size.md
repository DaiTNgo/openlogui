# Whole-interface text size

Status: resolved

Zoom in/out changes the Data Font size only (`src/settings/cmds.rs`). NSH 0.10 has `set_font_scale` for an app's own text size.

## Question
Do users need the rest of the interface to scale too? It would need a setting (the Settings page list was fixed on 2026-12-21) and a pass over fixed sizes (`kit::size`, `text_fits` guard).

## Comments

2026-12-24: Done as Settings > Appearance, 90/100/110%; tests pass. Left: look at 110% on screen.

2026-12-24: Checked by the user in the app, 110% included: OK.
