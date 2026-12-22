# Deviations

Every place where the code departs from the project's Rust standards is listed here. The policy is in section 6.1 of [docs/standards.md](docs/standards.md): a deviation is allowed only when there is no alternative, and it is recorded both here and in a comment beside the code.

`cargo xtask deviations` checks that the code and this register agree, in both directions.

**There are no deviations.**

**To add one,** follow this form.

An entry is a second-level heading that starts with the next identifier (`DEV-001`, `DEV-002` and so on) and a short title. Below it, in this order:

- a line reading `Status: active` (or `Status: retired` once the code is gone; entries are never deleted);
- the rule it breaks;
- the file and item it applies to;
- the alternatives tried, and why each failed;
- the measurements, where speed is the reason: the SPRT match result and the benchmark numbers;
- who approved it, and when.
