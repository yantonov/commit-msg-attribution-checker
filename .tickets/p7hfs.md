---
title: "Remove comments that restate the code and spec references from src and tests"
status: closed
priority: 2
deps: []
attachments: []
created: 2026-11-15T09:38:24Z
updated: 2026-11-15T09:44:36Z
closed-at: 2026-11-15T09:44:36Z
---
About 1285 comment lines across 20 .rs files, of which 338 carry a (spec §X.Y) or criterion-N reference. Code that quotes the spec has to be maintained against it, and most of these lines only restate what the adjacent code already says.

Rule applied: delete a line whose content is re-derivable from the code it sits on; keep a line that states a non-obvious reason or constraint the code cannot show; drop every spec reference, keeping the sentence when it still stands on its own, and trim docstrings to the reason for the module or function rather than a restatement of the behaviour. Assertion literals keep their meaning without the reference. tests/dogfood.rs fixture commit bodies are historical bytes and are not comments: untouched.

Done when: no spec/criterion reference remains in src or tests; make check is green; doc/spec.md unchanged (no behaviour change).
