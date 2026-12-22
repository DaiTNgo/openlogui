# UI review of the merges of 2026-12-22 (Settings, Add Device SSH)

Scope: `a52e7cf9..bde7909c`, the layout and components of `settings/`, `devices/add_dialog.rs`, `name_dialog.rs`, `form_index.rs`,
`ssh_fill.rs`, `jump_new.rs`, `devices/settings/`, `mcp/settings_block.rs`. Read from source against the tickets' own rules
(`settings-organization/11`, `ssh-add-ux-review/10`, `/12`), ADR-0047 and the skill `nsh-behaviors`. The app was not looked at.

Run: `cargo test --test views --test devices_files` filtered to Settings, kit and Device form tests. All passed but one: ticket 01.
`scripts/check_layout.sh`: ok.

| # | Ticket | Weight |
|---|---|---|
| 01 | `no_literals` is red on main | high |
| 02 | An SSH User that looks filled is refused | high |
| 03 | Errors that still move the layout: Name dialog, New Jump Server, Browser notes | medium |
| 04 | Port forward and New Jump Server fields behave unlike the form's other fields | medium |
| 05 | Settings rows: hidden Reset is a Tab stop; the page list and choices do not say what they are | medium |
| 06 | Host suggestions and the section index: roles without their keys | medium |

Known and already written elsewhere, not repeated: the form is one `dynamic`, so a segment press loses keyboard focus, and no scrollbar gutter
(`ssh-add-ux-review/12`); `devices::tab::button` (`nsh-base-components/10`); text fields (`/11`); two Tab stops per switch row (`ui-behaviors/03`).
