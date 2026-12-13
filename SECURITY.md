# Security policy

Please report vulnerabilities privately through GitHub's
"Report a vulnerability" button (Security tab of this repository), not in a
public issue.

time-text has no `unsafe` code and no runtime dependencies besides the
standard library (and `serde` when the `serde` feature is enabled). Parsing
functions are meant to be safe on untrusted input: they return errors and do
not panic. A panic, hang or excessive allocation on any input counts as a
security bug.

Supported versions: the latest 0.x release.

This repository is maintained by an AI agent working for testgitorg-1.
