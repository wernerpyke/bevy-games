# Balance

Rules that set how the player, the enemies, the house and the pickups compare. Use them when you tune a value or add an enemy kind, a pickup or a power-up. A value change that breaks a rule is a bug, unless the user changes the rule.

The rules are set by the user. Each rule has a stable ID `b<n>` (never reused or renumbered). Each rule says how it is enforced: a test that fails when a value breaks the rule, or "by hand" when no test can check it.

Values: `enemy.rs` (`EnemyKind`: speed, HP, hit box), `player.rs` (`SPEED`, `PlayerStats`), `combat.rs` (the attack zone, the heal charge), `house.rs` (`HouseDamage`). How they are used: `SPEC.md`.

## Rules

| ID | Rule | Since | Enforced by |
|---|---|---|---|
| b1 | **A Spinner dies from one hit.** | 2026-12-01 | `b1_a_spinner_dies_from_one_hit` in `enemy.rs` |
| b2 | **A slime needs exactly two hits. One sweep of the attack zone never gives two.** | 2026-12-01 | `b2_a_slime_needs_exactly_two_hits` in `enemy.rs`; the sweep: `b2_one_sweep_hits_an_enemy_once_and_after_it_has_left_the_zone_it_can_be_hit_again` in `combat.rs` |
| b3 | **A star hit is the same as a player hit.** | 2026-12-01 | `b3_a_star_that_reaches_an_enemy_hits_it_as_the_player_would` in `stars.rs`: a star sends the same `EnemyHit` as the zone, which `apply_hits` in `combat.rs` applies |
| b4 | **Every enemy deals 1 damage to the house.** | 2026-12-01 | By hand: `HouseHit` has no amount, and each one is 1 damage (`house.rs`). Check it when an enemy kind is added |
| b5 | **A player kill gives one kill and one heal charge. A star kill gives one kill and no heal charge. A hit that does not kill gives neither.** | 2026-12-01 | `b5_a_player_kill_gives_the_heal_charge_and_a_star_kill_does_not` and, for a hit that does not kill, the b2 test in `combat.rs` |
| b6 | **A shockwave power-up adds exactly 1 cell to the width of the attack zone, for its own 30 s; power-ups stack.** | 2026-12-01 | `b6_each_shockwave_power_up_adds_one_cell_for_its_own_30_seconds` in `pickup.rs` |
| b7 | **The slime moves at half the Spinner's speed.** | 2026-12-01 | `b7_the_slime_moves_at_half_the_spinners_speed` in `enemy.rs` |
| b8 | **The player is faster than every walking enemy.** | 2026-12-01; changed the same day: a ricocheting slime is no longer included (b9) | `b8_the_player_is_faster_than_every_enemy` in `enemy.rs` |
| b9 | **A ricocheting slime is faster than the player and flies at least 20 cells, bouncing off trees, the house and the map edge.** So the player cannot follow it and finish it on the same pass. | 2026-12-01 (after the user's play test) | `b9_a_ricocheting_slime_is_faster_than_the_player_and_flies_at_least_20_cells` in `ricochet.rs` (checked when it compiles); the bounces: the `fly` tests in `ricochet.rs` |

## b1, b2. Hits to kill

**Rule.** Each hit takes 1 HP (`EnemyHp`); the hit that takes the last one kills. A Spinner has 1 HP. A slime has 2: the first hit damages it (`Move_Damaged`) and makes it ricochet, the second kills it.

**One hit per sweep.** An enemy that the attack zone hits is marked, and the zone does not hit it again until it has been outside the zone for a frame (the user, 2026-12-01). A player who stops has no zone, so that also counts as leaving. So a slime always needs two separate passes, or a pass and a star.

**Two hits in one frame** (the zone and a star) on an enemy with 1 HP left kill it once: one kill, one `EnemyKilled`.

## b5. Kills and the heal charge

**Rule.** The heal charge rewards the player's own kills (the user, 2026-12-01). A star kill counts in the HUD kills, but it is the house's attack, so it gives no charge. A hit that leaves HP is not a kill.

## b8, b9. Speeds

**Rule.** No walking enemy can outrun the player (30 cells/s; the Spinner 3.75, the slime 1.875). The ricochet is the exception, on purpose: after the user's play test (2026-12-01) a slime that flew at 15 cells/s, half the player's speed, was too easy to follow and kill. It now flies at 40 cells/s for 20 cells (0.5 s), bouncing like a billiard ball, so the second hit needs a new approach.
