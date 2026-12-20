---
name: Keep Specifications Updated
description: Keep the promises in the specifications true, and few
---
The normative specifications (`docs/*.md` and non-frozen `docs/rfcs/*.md`) cover what scripts, CI and stored data depend on. Where they are silent, the implementation may choose.

If a change to the code breaks or changes a promise in the specifications, update them to match. Don't update them to describe an edge case, the wording of messages or how the code works.

If you make a change to the normative specifications, update the code to match.

Ask the operator before you add a new promise. Don't flag code for behavior that the specifications leave out.

Frozen RFCs (`docs/rfcs/` files marked as frozen) are historical records preserved for context only. They are expected to diverge from the current code and specifications over time. Do not modify frozen RFCs, and do not flag code as inconsistent with a frozen RFC.
