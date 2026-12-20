# Bundled themes

`one.json`, `ayu.json`, `gruvbox.json` and `LICENSES` are copied unchanged
from `assets/themes/` of the Zed repository
(https://github.com/zed-industries/zed), commit
`eadffde6e96b08b7016f44cdaba81d62a91198f2` (2026-11-30). Each theme keeps the
MIT license of its original author, listed in `LICENSES`. No Zed code is used:
`log_core::zed_theme` reads these files on its own.

These Zed files are no longer what the app shows: the built-in themes are nsh theme files
(`crates/log_nsh/assets/themes`, generated from these once by `log_nsh/tests/views/kit_themes_gen.rs`). Only One's file is
compiled into the app (the Zed importer takes what a dark Zed theme leaves out from One Dark); Ayu and Gruvbox
are compiled in with the `bundled-zed` feature, for the generator and the tests.
