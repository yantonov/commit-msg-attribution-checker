---
title: "Drop the historical commit fixtures from the dogfood test"
status: closed
priority: 2
deps: []
attachments: []
created: 2026-11-15T10:04:12Z
updated: 2026-11-15T10:04:56Z
closed-at: 2026-11-15T10:04:56Z
---
tests/dogfood.rs embeds two messages read out of git history (SPEC_COMMIT, BACKLOG_COMMIT) with their SHAs, plus a fixture whose body says it replays them. They are the only comments and constants in the tree that point at a past decision instead of at current behaviour, and the SHAs cannot be checked from a fresh clone anyway: the test asserts prose still passes, not that those commits existed.

The property they cover is that this project's prose names Claude, Codex, Cursor and Amp without being a footer, and PROSE_NAMING_TOOLS plus the other prose fixtures already state it. Remove the two history constants, their LEGITIMATE entries, the replay wording, and the git-history rationale in the module doc.

Done when: dogfood.rs holds no commit SHA and no wording about history or replay; the remaining prose fixtures still pass; make check is green.
