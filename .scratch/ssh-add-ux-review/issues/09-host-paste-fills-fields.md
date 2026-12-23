# 09: Pasting user@host:port into Host fills the three fields

**Status:** done — pasted user@host:port and ssh commands fill the fields (683d306e) [code read 2026-12-23, not built or tested]

Same as add-device-ux/09, first bullet only, because the new layout makes Host the first, focused field: a paste or typed `user@host[:port]` or `ssh -p 2222 user@host` splits into User, Host, Port and says so once ("Filled user and port"). The other bullets of that ticket (config suggestions, Browse for key, User placeholder) stay there.
