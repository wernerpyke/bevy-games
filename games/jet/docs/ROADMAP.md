# Roadmap: Jet

Next free ID: `jet003`.

Open items for Jet. The rules for all roadmaps are in `dev-docs/ROADMAP.md`, and the kit items in `dev-docs/extensions/ROADMAP.md`. Done items are in `dev-docs/ROADMAP-completed.md`. Open questions are also in `SPEC.md` section 13.

Kit item about Jet code: `gk006` (move the swarm follower and the ricochet to the kit when a second game needs them).

### jet001. A forest that changes while playing (priority 1)

Goal: the forest grows, burns or is cut while the game runs, so the field changes over a long game (Jet's brief, `SPEC.md` section 5, `adr-jt12`). The design is not set: ask the user how and when the forest changes (trees growing in at the edges, trees the slime or a power-up removes, a timer, the level).

Considerations: the path is built and seen working (step 8 stub, 2026-12-01). Setting a cell of the forest `CellArea` makes the kit rebuild the collision world, redraws all trees, and rebuilds the flow fields of every body width and the slime spawn places (`swarm.rs`). The script command `forest:<column>:<row>:<on|off>[:<width>:<height>]` does it by hand. Known issues: a tree planted on the player, an enemy or a pickup leaves it inside the tree (decide what happens); a change can cut off a pocket, where an enemy then has no way to the house (today it switches targets); a full field rebuild takes about 3 ms, fine for a change now and then, not for every frame.

### jet002. More enemy kinds, pickups and power-ups (priority 2)

Goal: more variety after step 8 of the Jet port (the slime, the star, the shockwave power-up). Named by the user so far: a power-up that raises the number of stars in a burst (`HouseStats::stars`), and one that raises the house's max HP (the liquid fill shows any max HP with no new art, `adr-jt25`; `HouseDamage` holds the max HP). Ideas from the brief: a pickup that kills every enemy on screen.

Considerations: a new enemy kind is a row of `EnemyKind` (speed, width, HP, art; a new width gets its fields and spawn places with no other change, `adr-x67`). A new pickup is a row of `PickupKind` (art, weight) and an arm where it is collected (`adr-jt24`). Power-ups change only `PlayerStats` or `HouseStats`. Check the balance rules (`balance.md`) for each one, and add a rule when the user sets one. A pickup could blink in its last seconds before it expires (not asked for yet).
