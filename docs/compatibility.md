# Scope and compatibility plan

Keep one Rust library. First validate a forest of rest joints without sorting its rows.
Then match prepared source and target skeletons and expose every decision by source index.
Use only synthetic rigs. No host migration, file reader, FFI layer or executable service.

## Reference at Overtone f1d095b11

| Reference | What crosses the boundary |
| --- | --- |
| borrow/skeleton, Onto | Joint names, parents and absolute rest frames. Leave meshes, face indices, neck rings and donor centring out. |
| borrow/humanoid, matching, stated | Preserve sided tool aliases and the distinction between ordinary names and locally numbered twists or chains. Resolve author statements into index choices before the call. |
| borrow/paired | Borrow changes parents, chooses a holder per target and computes swings. Intake additionally reads unnamed strands on a copy, lays cloth and resolves fallbacks in hers. Keep a reusable correspondence separate from both policies. |
| take-in/donor, whose, strands | Preserve source rows even where intake folds aliases. Hosts choose the source, handle group provenance, palette ambiguity and manual picks, and decide what to do with long strands. |
| rig, rebone, formats | Rig reconstruction, reference tables, slot recovery and one-to-one assignment solve different problems. A correspondence can have several sources for one target. |

Check validation errors, stable order, both sides of aliases, duplicate targets, manual
choices, twist evidence, chains and ties. Compare against source rules before any
migration. Synthetic tests alone cannot establish full parity with either workflow.
