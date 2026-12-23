# 05: Default Logs and Device Variables are edited in Open Files

**What to build:** Default Logs and Device Variables left the Device form; their home is the Open Files picker when a Device is chosen.

- At the top, "Default logs of <device>": the stored entries, ticked. Each file row of the listing has a pin: "Keep" adds it, "Default" takes it out. Folder entries (ending "/") mean what they did; entries not listed are never lost.
- Under the list, "Variables of <device> · fill {name} in commands": name and value rows edited in place, plus "Add variable"; same validation as the old field (`parse_vars`). A stored ADB `package` keeps working.
- Saved to the Device at once (and put on an unsaved Settings draft of it). Keyboard accessible, pins have accessible names, no layout shift on hover or toggle. Agent/MCP behaviour unchanged.

**Blocked by:** None.

**Status:** done

- [x] Keep and Default change the stored entries, the others stay
- [x] Variables are saved as typed; a line not kept is said
- [x] No row moves when a pin is toggled: the group lists what the Device had when chosen (one taken out stays, to be kept again; one kept below shows there the next time)

Notes: a file a folder entry covers shows "Default", off (take out the folder in the group). A path with a space or a comma cannot be kept (the entries are stored separated by them). ADB shows its group only when it has entries, and nothing is added there (the picker lists no files of it).
