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
| b10 | **The pace: about 2 enemies on screen at 10 s, about 6 Spinners at 30 s, slimes from 30 s, the first pickup at about 4 on screen.** | 2026-12-02 (after the user's play test) | `b10_the_pace_reaches_two_enemies_at_10_s_and_six_spinners_at_30_s` in `spawning.rs`; the first pickup level by hand (`FIRST_PICKUP_LEVEL` in `pickup.rs`) |

## b1, b2. Hits to kill

**Rule.** Each hit takes 1 HP (`EnemyHp`); the hit that takes the last one kills. A Spinner has 1 HP. A slime has 2: the first hit damages it (`Move_Damaged`) and makes it ricochet, the second kills it.

**One hit per sweep.** An enemy that the attack zone hits is marked, and the zone does not hit it again until it has been outside the zone for a frame (the user, 2026-12-01). A player who stops has no zone, so that also counts as leaving. So a slime always needs two separate passes, or a pass and a star.

**Two hits in one frame** (the zone and a star) on an enemy with 1 HP left kill it once: one kill, one `EnemyKilled`.

## b5. Kills and the heal charge

**Rule.** The heal charge rewards the player's own kills (the user, 2026-12-01). A star kill counts in the HUD kills, but it is the house's attack, so it gives no charge. A hit that leaves HP is not a kill.

## b8, b9. Speeds

**Rule.** No walking enemy can outrun the player (30 cells/s; the Spinner 3.75, the slime 1.875). The ricochet is the exception, on purpose: after the user's play test (2026-12-01) a slime that flew at 15 cells/s, half the player's speed, was too easy to follow and kill. It now flies at 40 cells/s for 20 cells (0.5 s), bouncing like a billiard ball, so the second hit needs a new approach.

## b10. Difficulty ramp and pace

**Rule.** The user set these targets after a play test (2026-12-02). The ramp before it was too slow, and the first power-up came before the second kill.
- About 2 enemies on screen at 10 s.
- About 6 Spinners on screen at 30 s.
- Slimes from 30 s.
- The first pickup when about 4 enemies are on screen.

Levels stay the mechanism: finer levels and calibrated values, not a new system. An undefended house may fall quickly. Groups of 2 may come earlier than they did before.

**How the estimates are made.**
- The spawn gap is drawn once per level from its range. The estimates use the middle of the range.
- *Enemies on screen* is the most that are alive at once when the player kills none. It is the spawn rate multiplied by the walk from the field edge to the house: about 4 s for a Spinner and 8 s for a slime (half speed, b7). From 30 s, 20% are slimes, so the average walk is 4.8 s. A player who kills enemies keeps the number lower.
- *Power-ups within 30 s* counts the pickups that appear in the 30 s from that time. About 56% are stars and 44% shockwaves (weights 1.25 and 1, the user 2026-12-02). A pickup lies on the field for 10 s.

**The ramp** (`spawning.rs`, `pickup.rs`):
- The first enemy comes after 1 s.
- The level goes up every 5 s.
- Each of levels 0 to 6 has its own gap range (`GAPS`). From level 6 (30 s), the gap stays at 0.5 – 0.85 s.
- Slimes start at level 6 (30 s), at 20%.
- The first pickup comes at the start of level 4 (20 s), then one every 10.7 s. Stars come 25% more often than with the old 12 s and 50/50, and shockwaves as often as before (one per 24 s on average; the user, 2026-12-02).
- The group size is 1 + 0.02 per level, rounded.

| Time | Level | Group | Spawn gap (middle) | Slimes | Estimated number of enemies on-screen | Estimated power-ups within 30 s |
|---|---|---|---|---|---|---|
| 0 s | 0 | 1 | 2.0 – 3.4 s (2.7) | no | 1 – 2 | 1 (at 20 s) |
| 5 s | 1 | 1 | 1.8 – 3.2 s (2.5) | no | 1 – 2 | 2 |
| 10 s | 2 | 1 | 1.6 – 3.2 s (2.4) | no | 2 | 2 |
| 15 s | 3 | 1 | 1.0 – 2.0 s (1.5) | no | 3 | 3 |
| 20 s | 4 | 1 | 0.8 – 1.4 s (1.1) | no | 4 (first pickup) | 3 |
| 25 s | 5 | 1 | 0.6 – 1.0 s (0.8) | no | 5 | 3 |
| 30 s | 6 | 1 | 0.5 – 0.85 s (0.67) | 20% | 6, growing to 7 as the slimes come in | 3 |
| 45 s | 9 | 1 | 0.5 – 0.85 s (0.67) | 20% | 7 | 3 |
| 60 s | 12 | 1 | 0.5 – 0.85 s (0.67) | 20% | 7 | 3 |
| 125 s | 25 | 2 | 0.5 – 0.85 s (0.67) | 20% | 14 | about 3 |
| 375 s | 75 | 3 | 0.5 – 0.85 s (0.67) | 20% | 21 | about 3 |

The gap ranges are first values, tuned by play. A scripted run (2026-12-02) showed the timing in the game:
- the first enemy at 1.0 s;
- a level-up every 5 s;
- the first pickup at 20 s;
- a gap of 0.58 s at level 6, with a slime soon after.

**The ramp before** (2026-11-26 to 2026-12-02). Kept for comparison.
- The first group spawned one gap (2 – 4 s) after the start.
- The level went up every 10 s.
- The gap fell by a formula to 0.8 – 1.2 s at level 7 (70 s).
- Slimes came from 30 s.
- A pickup came every 12 s, the first at 12 s.
- There were about 2 enemies on screen at 25 s and about 5 at 80 s.
