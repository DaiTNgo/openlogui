# 09: Pasting user@host:port into Host fills the three fields

**Status:** ready-for-human (implemented 2026-12-22; not compiled or tested)

Same as add-device-ux/09, first bullet only, because the new layout makes Host the first, focused field: a paste or typed `user@host[:port]` or `ssh -p 2222 user@host` splits into User, Host, Port and says so once ("Filled user and port"). The other bullets of that ticket (config suggestions, Browse for key, User placeholder) stay there.
