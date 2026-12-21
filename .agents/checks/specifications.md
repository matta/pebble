---
name: Keep Specifications Updated
description: Keep the promises in the specifications true, and few
---
The normative specifications (`docs/*.md`) list what users and scripts can rely on. Unspecified behavior is not a bug.

If a change to the code breaks or changes a promise in the specifications, update them to match. Don't update them to describe an edge case, the wording of messages or how the code works.

If you add a promise to the specifications, make sure that the code keeps it. If you remove one, leave the code alone.

Ask the operator before you add a promise. Don't flag code for behavior that the specifications leave out. If the code breaks a promise in a way that isn't worth fixing (see "What is worth doing" in `AGENTS.md`), suggest loosening the promise.
