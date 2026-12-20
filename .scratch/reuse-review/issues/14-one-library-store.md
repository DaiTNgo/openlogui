# 14: One cached per-format library store

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

`saved_scope_store.rs` and `hl_template_store.rs` repeat `same_name` (72 / 108), `load`/`save_to` (83-95 / 114-126), `fix`, `default_id`, `get`, `key_of`, `name_is_free` (129 / 191) and the process cache `STORE` + `slot` + `with` + `update` (216-245 / 373-400). `formats.rs:85 LIB` and `:200 CHOICES` hand-write the same "reload when the config folder changes" cache.

Bug in passing: `formats.rs:229 choose_for` saves with plain `std::fs::write`, not `write_atomic` (missed by lib-over-handwritten 04).

- [ ] One generic cached JSON file (in `config_file.rs`) used by the 2 stores and formats.rs
- [ ] One trait/helper for "named items per format with a ★ default" (same_name, name_is_free, default_id)
- [ ] `choose_for` writes atomically
- [ ] Store tests (`cargo test` of these modules only) green
