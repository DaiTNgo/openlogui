# 02: The same keys in a Focus Tab

Status: ready-for-agent

**Blocked by:** 01.

## Do

When a Focus Tab's list has the keys (`Fp::keys_here`), the keys of 01 move through the lines that tab lists. Each step does what a click on a line there does (`ListKind::press`): the Main View goes to the line too. When the keys are not there, 01 applies to the Main View.

The Focus Window keeps its own fixed keys: check which of these it already takes before binding.

## Done when

A test: press a line in a Focus Tab, ↓ takes the next listed line (not the next line of the file) and the Main View shows it; press a line in the Main View, ↓ moves there.
