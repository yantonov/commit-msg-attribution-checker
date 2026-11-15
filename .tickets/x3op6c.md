---
title: "Cut comments that restate the code or a test, keeping only the why"
status: closed
priority: 2
deps: []
attachments: []
created: 2026-11-15T09:52:41Z
updated: 2026-11-15T10:01:10Z
closed-at: 2026-11-15T10:01:10Z
---
Follow-up to p7hfs, which removed 338 spec references but left 1190 comment lines. This crate is binary-only (no lib.rs), so no /// serves a docs consumer. About 540 of the 1190 restate an identifier or a shape a test already asserts byte-for-byte. The spec and the tests are the authority for behaviour; a comment that repeats them is a second copy that goes stale.

Rules, applied mechanically:
1. Delete a doc or comment whose content is a rename away from the identifier it sits on, or whose content is asserted byte-for-byte by a test.
2. Keep a comment that states a rejected alternative, or a constraint from outside the crate: git behaviour, OS semantics, an AGENTS.md MUST.
3. main.rs /// lines are clap help text that renders --help, so they are user-facing and stay.

Done when: comment lines are at or below 650 across src and tests; every survivor passes rule 2; make check is green; doc/spec.md unchanged.
