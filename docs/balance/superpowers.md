# Superpower balance — scripted AI vs RL agent (Phase 1)

Status: **China's Titan perk is a cost discount at `RULES_VERSION` 21 (2026-12-08)**, after the AI stalls were fixed and the Titan and Europa surcharges retuned at rules 20: Europa and Titan seats almost all finish; Phase 1, both campaigns, Titan, Europa and the ASI Crisis are within about 4 points of the fair share at normal and hard, Ceres within about 6, Mars within 9 (a joint search over EU and USA perks found nothing better; next section). The nightly job checks rotated 5-player baselines for every mode. Human play is still unmeasured. Sections 1–2 are the measurement at `RULES_VERSION` 11 (commit `c5d35f1`);
section 0 records what changed afterwards (`RULES_VERSION` 12); the section "Check at `RULES_VERSION` 14" re-measures everything after the Ceres, Europa,
Enceladus and Pluto work (commit `37b99ba`). It compares how the five superpowers do when played by the scripted AI (`crates/ai`)
and by the RL balance probe (`rl/`, BC warm start + PPO). Both are machine players; human play is still unmeasured.

## Change at `RULES_VERSION` 21 (2026-12-08)

**China's Titan perk is a cost, not a turn**, the follow-up named at rules 20 and the same change rules 19 made on Mars. China had a turn off every
Titan build (`titan_build_turns_bonus`) and another off the `OceanDrill` (`titan_drill_turns_bonus`); a turn saved is worth most to the time-bound hard
AI, so China won 20 % of Titan seats at normal and 34 % at hard. Both bonuses are now 0 for everyone (the fields stay in the view and the protocol), China
keeps its general perk (a turn off every build everywhere), and the Titan surcharges were searched again (60 iterations, normal and hard, seeds 42 and 4242,
400 games each). Removing the turns alone dropped China to 14 % / 24 %; a China multiplier of 960 already brought it back to 29 % / 33 %.

| Multiplier | USA | China | EU | India | Consortium |
|---|---|---|---|---|---|
| Titan (was) | 980 | 965 (1000) | 1045 (1030) | 960 | 960 |

Results with seats rotated (400 games per seed, USA / China / EU / India / Consortium, largest gap from the fair share in points):

| Mode | Seeds | normal | hard | gap normal | gap hard (rules 20) |
|---|---|---|---|---:|---:|
| Titan | 42, 9000 | 26.9 / 25.6 / 24.9 / 28.0 / 27.8 | 32.4 / 28.1 / 26.8 / 31.8 / 28.0 | **1.8** (6.1) | **3.0** (4.2) |
| Titan | 9000, 777 (not searched) | 24.1 / 27.1 / 24.6 / 25.5 / 29.4 | 31.4 / 29.1 / 25.4 / 31.1 / 29.4 | 3.2 | 3.9 |
| Grand | 42, 9000 | 24.5 / 20.4 / 22.0 / 23.0 / 20.6 | 26.8 / 21.4 / 22.4 / 20.6 / 25.5 | 2.4 (1.9) | 3.4 (3.2) |

The other modes do not use Titan costs and are unchanged. **Tests changed.** Golden scripted game hash (`7_915_020_774_780_939_389`). Baselines regenerated:
`titan-baseline.json` and the rotated Titan and Grand files (the others are byte-identical).

## Change at `RULES_VERSION` 20 (2026-12-08)

Four pieces, the first two found while looking at seats that never finished:

1. **Europa AI lost its first Clipper** (`crates/ai`, no rules change). About 5 % of Europa seats built everything for the Jovian infrastructure goal
   except a `ClipperProbe` at the flyby. The lunar Energy stock runs dry in the Europa scenario (the AI does not manage the Moon there), and the flyby
   launch waited for a 25 Energy reserve, although the launch itself burns no Energy. The first Clipper now skips that reserve, and extra flyby craft leave
   one slot free per rival with no Clipper yet (14 slots against 15 wanted by five full fleets). Europa finished seats (400 games, rotated, seed 9000):
   952 → 998 ‰ at normal, 963 → 998 ‰ at hard. The Titan stock-cover rule from rules 19 is now a shared helper used by the Mars, Ceres and Europa build
   orders too; it never triggered there in 400-game runs, so it only guards against the same stall.
2. **Two ice deposits near every Titan start** (mapgen, the rules change). One `IceMiner` cannot feed a Titan habitat, greenhouse and electrolyser,
   and starts whose only ice in reach was the guaranteed deposit never got a positive Water balance (a probe of 200 hard games: 28 such seats, the next ice
   5–7 hexes away, rarely taken by a rival). `TITAN_START_ICE_DEPOSITS = 2` within `TITAN_START_ICE_RADIUS` (3). Unfinished hard seats in those games:
   28 → 5, and the five finished two goals and only ran out of turns on the ocean goal; normal has none.
3. **Europa surcharges retuned** after (1), averaged over four seeds (42, 4242, 9000, 777; 400 games each). Europa wins are shared on the first winning
   turn, so the multiplier has sharp steps: India's share drops from 49 % at 937 to 35 % at 940 and 23 % at 946. Searched from India at 938.
4. **Titan surcharges retuned** for the new maps (two seeds), a small gain (worst gap 7.0 → 6.2 on the search seeds).

| Multiplier | USA | China | EU | India | Consortium |
|---|---|---|---|---|---|
| Titan (was) | 980 (970) | 1000 | 1030 (1035) | 960 (965) | 960 |
| Europa (was) | 945 (940) | 980 (990) | 950 | 938 (930) | 1005 (1000) |

**Mars: the EU and USA perks do not separate normal from hard.** The proposed fix was to lower the EU's atmosphere/MOXIE bonus (`mars_atmo_permille`)
and the USA's supply discount (`mars_supply_cost_permille`), compensating with the construction cost. Measured: the USA's supply discount has **no effect**
(the AI almost never sends Mars supply pods; 750 and 1000 give identical games), the EU's Mars solar bonus has none either, and the EU's atmosphere bonus and
construction cost both move the EU the same way at both difficulties (atmosphere 950: EU 18 % normal / 34 % hard; 900 at cost 1000: 8 % / 28 %). A joint
random search over the five Mars costs, the EU atmosphere bonus and the Consortium's (which shows the same normal-weak/hard-strong pattern) found nothing
better than the current values in 100 iterations on three seeds. The likely cause is structural: the hard AI builds two `AtmoProcessor`s and the normal AI one,
so the atmosphere perks pay twice at hard, while the normal AI is cost-bound. Mars stays at rules-19 values; fixing it needs a perk that acts on something
both AI levels build equally, or human data on which difficulty to weight.

Results with seats rotated (two seeds, 42 and 9000, 400 games each; largest gap from the fair share in points):

| Mode | normal | hard |
|---|---|---|
| Phase 1 | 4.1 | 2.5 |
| Moon → Mars | 3.2 | 3.0 |
| Grand | 1.9 | 3.2 |
| Mars | 8.9 | 7.9 |
| Titan | 6.1 | 4.2 |
| Ceres | 6.4 | 5.6 |
| Europa | 2.9 | 1.7 |
| ASI Crisis | 2.9 | 1.0 |

Remaining asymmetry worth a follow-up: on Titan, China is weak at normal and strong at hard (20 % / 34 %); China's Titan perks include a turn off every
build and off the `OceanDrill`, the same kind of time perk that was replaced by a cost discount on Mars at rules 19.

**Tests changed.** Golden scripted game hash (`8_166_767_571_137_288_466`, the state hash covers the Titan map); new test
`every_titan_start_has_two_ice_deposits_in_build_range`. All baselines in `docs/balance/` and `docs/balance/rotated/` regenerated.

## Change at `RULES_VERSION` 19 (2026-12-07)

Three changes, tuned together against **normal and hard with seats rotated** (`--rotate`, 5 players):

1. **Phase 1 general perks.** Private Consortium starts with +250 Credits and no extra Minerals (was +250 / +20); China's construction costs 102 %
   (was 102.5 %) and it still builds a turn faster; India loses its 1.5 % construction discount (it keeps 30 % cheaper Earth cargo). Searched over Phase 1,
   the Moon → Mars campaign and the Grand campaign at both difficulties at once (6 runs of 400 games per point, seed 42).
2. **China's Mars perk is a cost, not a turn** (owner decision, option (a) of the rules-18 note): `mars_build_turns_bonus` is 0 for everyone, and China's
   `mars_cost_permille_bonus` drops to 955. China still builds a turn faster everywhere through its general perk.
3. **World surcharges retuned** for the new general perks, in dependency order Mars → Titan → Ceres → Europa, with the objective averaged over two seeds
   (42 and 4242, 400 games each) because Mars and Europa overfit a single seed. Europa was re-searched on three seeds (adding 9000) after the first values gave
   11 points on seed 9000; the new search found nothing better than noise on seed 777, so its first values stayed.

| Perk | USA | China | EU | India | Consortium |
|---|---|---|---|---|---|
| Construction cost (general) | 1000 | 1020 (1025) | 1000 | 1000 (985) | 1000 |
| Starting bonus | – | – | – | – | +250 Cr (+250 Cr, +20 Min) |
| Mars build turns | 0 | 0 (−1) | 0 | 0 | 0 |
| Mars surcharge | 970 (955) | 955 (990) | 1040 (1030) | 955 (960) | 930 (925) |
| Titan surcharge | 970 (975) | 1000 (995) | 1035 (1030) | 965 (985) | 960 (950) |
| Ceres surcharge | 945 (945) | 1030 (1015) | 1045 (1030) | 970 (1000) | 970 (995) |
| Europa surcharge | 940 (930) | 990 (955) | 950 (935) | 930 (945) | 1000 (1010) |

**Result.** Share of seats that won (Phase 1: were pioneers), 400 games per seed, averaged over seeds 42 and 9000 (seed 9000 was not used by any search
except Europa's second one), USA / China / EU / India / Consortium. "Before" is the largest gap at rules 18 (Phase 1 and the campaigns: the first rules-19
measurement before tuning, seed 42; the worlds: the rules-18 table below).

| Mode | Difficulty | Fair | Shares | Largest gap (before → after) |
|---|---|---:|---|---:|
| Phase 1 | normal | 20.7 | 21 / 18 / 25 / 22 / 17 | 8.1 → **4.1** |
| Phase 1 | hard | 21.5 | 20 / 20 / 23 / 20.5 / 24 | 3.4 → 2.5 |
| Moon → Mars | normal | 23.5 | 26.5 / 22 / 25 / 23.5 / 20 | 7.3 → **3.2** |
| Moon → Mars | hard | 23.9 | 27 / 22 / 24 / 21.5 / 25 | 4.9 → 3.0 |
| Grand | normal | 22.2 | 24.5 / 21 / 22 / 23 / 20 | 6.9 → **2.3** |
| Grand | hard | 22.6 | 26 / 22 / 22 / 19 / 25 | 4.2 → 3.8 |
| Mars | normal | 26.2 | 35 / 32 / 17 / 27 / 20 | 9 → 8.9 |
| Mars | hard | 26.9 | 22 / 22 / 35 / 21 / 35 | 9 → 7.9 |
| Titan | normal | 25.9 | 27 / 22 / 21 / 32 / 27 | 6 → 6.2 |
| Titan | hard | 30.3 | 35 / 34 / 28 / 29 / 26 | 7 → 4.4 |
| Ceres | normal | 28.8 | 35 / 32 / 27 / 25.5 / 25 | 7 → 6.4 |
| Ceres | hard | 23.0 | 29 / 22 / 18 / 22 / 24 | 4 → 5.6 |
| Europa | normal | 41.6 | 36 / 40 / 46.5 / 45 / 40 | 3 → 5.9 |
| Europa | hard | 42.2 | 35 / 45.5 / 45 / 46.5 / 39 | 5 → 7.5 |
| ASI Crisis | normal | 58.4 | 59.5 / 60 / 55.5 / 57.5 / 59 | 3 → 2.9 |
| ASI Crisis | hard | 64.8 | 66 / 64 / 64 / 64 / 65.5 | 2 → 1.0 |

The general perks were the point of this change: Phase 1 and both campaigns are now within about 4 points at both difficulties (the Consortium led with 29 %
and USA trailed with 15 % in Phase 1 at normal). The worlds absorb the new general perks at about their rules-18 gaps; Europa is a little worse (up to 11
points on seed 9000 alone, 5–6 on seeds 42, 4242 and 777), Titan hard better. Per-seed gaps are 1–5 points above these averages: a 400-game share moves by
about ±2 points from noise alone, and the scripted AI has hard thresholds (15 permille on one surcharge can swing a superpower by 15 points on Mars).

**Mars is still at about 9 points, but no longer because of China.** China now wins 32 % at normal and 22 % at hard. The gap is EU (17 % at normal, 35 % at
hard) against USA (35 % at normal, 22 % at hard): EU's atmosphere and solar yields pay off in time-bound races and USA's cheaper launches and supplies in
resource-bound ones, so one cost multiplier again pulls the two difficulties apart. The next lever would be EU's `mars_atmo_permille` or USA's supply discount.

**Titan AI stall fixed (mostly).** The scripted AI held a building back whenever it would push a projected Titan net negative and the producer that would fix
it (a methane harvester for Hydrocarbons, an ice miner for Water, …) had no reachable site, and it returned without ordering anything else, every turn, even
with a stock that covered the deficit for over a hundred turns. It now goes ahead when the stock covers the deficit for 60 turns
(`TITAN_STOCK_COVER_TURNS`) or, for Hydrocarbons, when no harvester site is reachable. Titan scenario, 4 players, 300 games, seed 42: normal seats that finish
went from 1158 to 1196 of 1200, hard from 1160 to 1169. The rest (about 2.5 % of hard seats, 0.3 % of normal) are starts with no second reachable ice
deposit: Titan water stays at or below zero, so the foothold goal (all life-support nets positive for 4 turns) never holds. Fixing that needs the map
generator to guarantee a second ice deposit near each start, or the AI to send water supply pods; neither is in this change. The Titan test uses seed 42 again.

**Nightly job.** `docs/balance/rotated/` holds 16 baselines (8 modes × normal and hard, 5 players, 200 games, seed 9000, `--rotate`). With `--rotate` the
sim adds `superpower<N>_win_permille` metrics, so a perk change that shifts one superpower's share fails the nightly check. All eight older baselines were
regenerated for rules 19.

**Tests changed.** Golden scripted game hash (`6_401_669_975_518_727_216`); China's outpost price in the contested-hex test (40 Minerals at 1020 rounds down to
40); India's build test now expects the base price; the web perk-price test uses a Chinese Habitat (60 × 1.02 = 61); the Ceres and Titan difficulty-ordering
tests allow easy and normal to tie on their 12-seat samples (300-game medians: Ceres 50 / 47 / 43, Titan 80 / 80 at rules 18).

**Next:** human playtests; Mars EU-vs-USA split (a non-cost perk); a second ice deposit near Titan starts; the RL probe beyond Phase 1.

## Change at `RULES_VERSION` 18 (2026-12-07)

The four world construction surcharges (`mars_`, `titan_`, `ceres_`, `europa_cost_permille_bonus`) were retuned against **normal and hard together,
with seats rotated** (`--rotate`). Nothing else changed. New values (old in brackets; above 1000 makes that world dearer for that superpower):

| World | USA | China | EU | India | Consortium |
|---|---|---|---|---|---|
| Mars | 955 (1000) | 990 (1010) | 1030 (1040) | 960 (915) | 925 (965) |
| Titan | 975 (970) | 995 (1000) | 1030 (1010) | 985 (985) | 950 (990) |
| Ceres | 945 (995) | 1015 (1025) | 1030 (1070) | 1000 (945) | 995 (950) |
| Europa | 930 (930) | 955 (955) | 935 (945) | 945 (950) | 1010 (1010) |

**Method.** Coordinate descent (steps 40 → 5 permille, then pairwise and random moves) with the objective "largest gap from the fair share over normal and hard",
5 players, scripted AI. Mars and Titan were searched on 400 games per point, then re-searched on 1000 games (seed 7); Ceres and Europa on 400, then 1000 games.
The worlds are coupled: the Titan scenario starts with Mars colonies (Titan supplies leave from the Mars launchpad), so Titan was retuned after Mars was fixed, and its
first values went from 7 points to 21 once the new Mars table was in. Ceres, Europa and the ASI Crisis also start with Mars bases, but their results did not move.

**Result.** Share of seats that won, 1000 games, rotated, USA / China / EU / India / Consortium; largest gap from the fair share in the last column.
Seed 50000 is disjoint from every search; seed 7 overlaps the 1000-game searches.

| Mode | Difficulty | Seed 7 | Seed 50000 | Largest gap (rules 17 → 18) |
|---|---|---|---|---:|
| Mars | normal | 33.5 / 17 / 16 / 33 / 27 | 31 / 17 / 21 / 27 / 30 | 38 → **9** |
| Mars | hard | 19 / 35 / 29 / 20 / 37 | 18 / 36 / 28 / 20 / 34 | 7 → 9 |
| Titan | normal | 26 / 25 / 20 / 29 / 30 | 27 / 21 / 22 / 26 / 31 | 11 → **6** |
| Titan | hard | 28 / 36 / 29 / 33 / 23 | 28 / 35 / 28.5 / 36 / 25 | 3 → 7 |
| Ceres | normal | 30 / 24 / 31 / 34 / 25 | 33 / 22 / 32 / 34 / 24 | 25 → **7** |
| Ceres | hard | 26 / 26.5 / 20 / 21 / 21 | 27 / 27 / 21 / 20 / 23 | 12 → **4** |
| Europa | normal | 37 / 35.5 / 38.5 / 38 / 36 | 37.5 / 33 / 39.6 / 36.5 / 36 | 6.5 → **3** |
| Europa | hard | 39 / 34 / 40 / 39 / 44 | 38.5 / 33 / 37.6 / 36 / 42 | 7 → **5** |
| ASI Crisis | normal | 60 / 56 / 56 / 60 / 62 | 58.5 / 54 / 56 / 56 / 58.5 | 3 → 3 |
| ASI Crisis | hard | 65 / 64 / 63 / 64 / 65 | 62 / 60 / 60 / 61 / 59 | 3 → 2 |

Every world is now within 9 points of the fair share at both difficulties (it was up to 38). Mars and Titan hard got a little worse to buy that.

**Mars cannot get below about 9 points with cost alone.** China wins 35 % at hard and 17 % at normal; USA and India the reverse. China's extra construction turn
decides time-bound races (hard), and costs decide resource-bound ones (normal), so one cost multiplier pulls the two difficulties in opposite directions.
Closing the gap needs a perk that is not a cost (for example trading part of China's Mars turn bonus for a discount), which is a design choice.

**Unchanged:** Phase 1 (the world surcharges are not used there), the 4- and 5-player Phase 1 baselines, Titan and Pluto baselines. The Moon → Mars and Grand
campaigns move by 1–2 points only (noise level at 300 games): their imbalance at normal (China about 15 %, Consortium about 30 %, fair 22 %) comes from the
Phase 1 general perks, which this change does not touch. The Mars, Ceres, Europa and ASI baselines were regenerated. The 4-player normal ASI baseline now has
80 % Crisis wins and 20 % total defeats (was 72.5 / 27.5 %, 40 games: three games more won).

**AI stall found on the way (not caused by this change):** about 4 % of normal-AI seats never finish Titan's ocean goal within 180 turns, before and after
this change (3836 and 3837 of 4000 seats finish, 1000 games, seed 42). The AI completes the foothold and hub goals and then stops ordering. Since rules 18 the
seed-42 game of `normal_ai_completes_standalone_titan_scenario_for_every_seat` hits one, so that test now uses seed 11. Easy and normal also finish Titan
within a turn of each other (300-game medians 80 and 79 at rules 17, 80 and 80 at rules 18), so the difficulty-ordering test now requires normal ≤ easy and hard < easy.

**Next:** fix the Titan ocean stall in the AI; decide whether China's Mars turn bonus should become a cost perk; tune the Phase 1 general perks for normal
(Consortium ahead, China behind, also in the campaigns); add rotated 5-player baselines for the outer worlds to the nightly job.

## Check at `RULES_VERSION` 17 (2026-12-07)

Nothing in the rules was changed; this re-measures every mode after the ASI work. Two sim additions made it possible:
the report now gives ASI Crisis wins and bases lost per superpower (`ASI superpower …` lines, `asi_win` / `asi_bases_lost` in JSON),
and `--rotate` rotates the superpowers across seats by game index. Without it seat `j` always plays `Superpower::ALL[j % 5]`
(USA is always player 0), so a seat-order effect looks like a superpower effect. All eight committed baselines pass unchanged.

Scripted AI, 5 players, 400 games, `--seed 42`, share of seats that won (Phase 1: were pioneers). Wins count ties, so the fair
share is the row total / 5. "rot" rows use `--rotate`. Order: USA / China / EU / India / Private Consortium.

| Mode | Difficulty | Fair | No rotation | Rotated | Largest gap (rotated) |
|---|---|---:|---|---|---:|
| ASI Crisis | hard | 65 | 63.5 / 62 / 64.5 / 64 / 59 | 68.5 / 64 / 64 / 66 / 64 | +3 |
| ASI Crisis | normal | 58 | 55 / 56 / 57 / 63 / 57 | 57 / 57 / 55 / 61 / 61 | −3 |
| Phase 1 | hard | 21 | 21 / 17.5 / 24.5 / 24 / 20 | 20 / 18 / 22 / 22 / 23.5 | −3 |
| Phase 1 + ASI | hard | 21 | 21 / 17 / 23 / 25 / 20 | 19.5 / 17 / 24 / 23.5 / 21.5 | −4 |
| Phase 1 | normal | 21 | 23 / 20 / 23 / 17 / 22 | 15 / 16 / 20.5 / 24 / 29 | +8 |
| Phase 1 + ASI | normal | 21 | 23 / 19 / 24 / 17 / 23 | 15 / 15 / 20 / 24 / 29.5 | +9 |
| Mars | hard | 27 | 22.5 / 26 / 24 / 33 / 32.5 | 30 / 23.5 / 27 / 34.5 / 22 | +7 |
| Mars | normal | 24 | 11 / 13 / 11 / 59.5 / 24 | 11 / 10 / 12.5 / **62** / 26 | **+38** |
| Titan | hard | 31 | 30.5 / 31 / 30.5 / 29 / 34.5 | 33 / 33 / 32 / 29 / 28.5 | −3 |
| Titan | normal | 27 | 28 / 24 / 38.5 / 19 / 20 | 28 / 16.5 / **38** / 26.5 / 24.5 | +11 |
| Ceres | hard | 23 | 19.5 / 28 / 20 / 25 / 20 | 14.5 / 19 / 14 / **35** / 31.5 | +12 |
| Ceres | normal | 26 | 7 / 16 / 9.5 / 52.5 / 43 | 10 / 18 / 12 / **51** / **39.5** | **+25** |
| Europa | hard | 38 | 38 / 30 / 36 / 39 / 44.5 | 44.5 / 37.5 / 34 / 31 / 44 | −7 |
| Europa | normal | 38 | 38 / 32.5 / 36 / 38 / 39 | 44 / 38 / 35 / 32 / 38.5 | +6.5 |

A 400-game share has a standard error of about ±2.5 points (seats in one game are correlated, so a little more).

**The ASI Crisis is balanced.** Every superpower is within 3–4 points of the fair share at both difficulties, and the bases each loses to the ASI
are within ±5 % of each other (hard, rotated: 769–795 per 1000 seats). It shares victories between surviving teams, so about 58–65 % of seats win and
21–27 % of games end in total defeat. **Turning ASI on in Phase 1 does not move the superpower balance** (same pioneer shares and mean finish turns, within noise),
even though an uprising happens in 90–93 % of 5-player games: most of them come after the first Phase 1 completion, when the later, harsher profile applies
and the sim keeps playing until everyone finishes.

**Hard is close to fair, except Ceres.** With rotation, Ceres hard puts India and the Consortium 9–12 points ahead: the rules-15 tuning was done without rotation,
so it partly offset a seat-order effect instead of a superpower one. Mars hard and Europa hard are at ±7.

**Normal is not balanced on the outer worlds.** The rules-15 surcharges were tuned on hard only. At normal, India wins 62 % of Mars games (fair 24 %) and
India and the Consortium win most Ceres games; EU leads Titan by 11 points. Probes on Mars and Ceres normal (rotated, 400 games, one change at a time):

| Change | Mars normal | Ceres normal |
|---|---|---|
| none | 11 / 10 / 12.5 / 62 / 26 | 10 / 18 / 12 / 51 / 39.5 |
| India Mars surcharge 915 → 975 | 16 / 17 / 17 / 47 / 35 | – |
| India Mars surcharge 915 → 1000 | 18 / 18.5 / 19.5 / 37 / 40 | – |
| India cargo 700 → 1000 | unchanged | unchanged |
| India construction 985 → 1000 | 13 / 13 / 14 / 56 / 28 | 13 / 22 / 16 / 28.5 / 50 |
| Consortium starting bonus off | 12.5 / 10 / 15 / 65.5 / 15.5 | 13 / 20 / 14 / 55.5 / 33 |
| Ceres India and Consortium surcharge → 1000 | – | 22.5 / 30 / 22 / 45 / 28 |
| every India perk → 1000 | 21.5 / 22 / 24 / 14.5 / **46.5** | 16 / 26.5 / 19 / 15 / **54** |

The normal AI's outer-world races are decided by construction cost: whoever has the largest total discount (general × world) wins most games, and removing
India's discounts only hands the lead to the Consortium, the next cheapest. The same probes move hard by a few points only (India Mars 950: hard
33 / 25 / 28 / 30 / 23). A single table cannot be tuned on one difficulty and expected to hold on the other.

What a fix needs:

1. Retune the outer-world surcharges against **both** normal and hard, **rotated**, with the objective "largest gap from the fair share" over the two difficulties,
   then check on a second seed. Mars and Ceres first, then Titan.
2. If no single table fits both, the cause is the race shape at normal (see "The outer races are too tight to absorb perks" above): give the normal AI's races more
   spread, or make the world perks less about cost.
3. Add `--rotate` to the 5-player baselines when they are next regenerated, and add rotated 5-player baselines for Ceres and Europa to the nightly job.
4. Phase 1 normal (rotated) has the Consortium 8 points ahead and USA/China 5–6 behind; Phase 1 hard is fine. Check it after step 1, since it uses the same
   general perks.

## Change at `RULES_VERSION` 15 (2026-12-03)

The owner asked to tune the superpowers without waiting for human playtests and to re-run the RL probe. Only perk tables in
`crates/core/src/data/superpowers.rs` changed; no goal, cost or target constant moved.

**Phase 1.** China's construction now costs 2.5 % more (`build_cost_permille` 1025; it still builds one turn faster), India's discount drops from 2.5 % to 1.5 % (985).
Scripted AI, 5 players, hard, pioneer-race share (fair 20 %; USA / China / EU / India / Consortium):

| Run | USA | China | EU | India | Consortium |
|---|---|---|---|---|---|
| rules 14, seed 42, 1000 games | 19.5 | 19.9 | 20.9 | 25.2 | 20.2 |
| rules 15, seed 42, 1000 games | 20.5 | 17.9 | 22.8 | 24.1 | 21.3 |
| rules 15, seed 7, 400 games (fair 21.5 with ties) | 21.0 | 17.2 | 24.0 | 23.8 | 21.5 |

**RL probe (Phase 1, 2 players vs easy AI, 100 games, median finish turn).** China, India and the Consortium were fine-tuned again for 200k PPO steps from
the same warm start under the new rules (`rl/logs/ft15/`); USA and EU are unchanged by the rule and keep their rules-14 numbers.

| Superpower | rules 14 | rules 15 |
|---|---|---|
| China | 70.5 | 72 |
| Private Consortium | 72 | 74.5 |
| India | 73 | 76 |
| USA | 76 | 76 |
| EU | 77 | 77 |

The spread between the fastest and the slowest superpower narrows from 6.5 to 5 turns. The 95 % interval of each median is about ±2 turns, so the
India and Consortium shifts are mostly noise; China still finishes first, but by less.

**Outer worlds.** The lever that moves outcomes smoothly is each world's per-superpower construction surcharge (`*_cost_permille_bonus`); the signature perks
(science, export, radiolysis…) barely change what the AI does. Values above 1000 make that world dearer for that superpower:

| World | USA | China | EU | India | Consortium |
|---|---|---|---|---|---|
| Mars (was India 975, Consortium 985) | 1000 | 1010 | 1040 | 915 | 965 |
| Titan (was India 965) | 970 | 1000 | 1010 | 985 | 990 |
| Ceres (was India 950) | 995 | 1025 | 1070 | 945 | 950 |
| Europa (was India 940) | 930 | 955 | 945 | 950 | 1010 |

They were found by coordinate descent over the sim (200 games per step, seed 42) and checked on seed 7 (400 games). Scenario win share,
5 players, hard (wins count ties, so the fair share is the row total / 5):

| Mode | rules 14 (seed 42) | rules 15, seed 42 | rules 15, seed 7 |
|---|---|---|---|
| Mars | 23.5 / 30 / 41 / 14 / 31.5 | 22.5 / 26 / 24 / 33 / 32.5 | 24 / 26 / 23 / 32 / 34 |
| Titan | 15.5 / 32 / 36.5 / 44 / 33.5 | 26 / 28.5 / 29.5 / 35 / 32.5 | 31 / 32 / 30 / 27 / 36 |
| Ceres | 18.5 / 30.5 / 33 / 19 / 13.5 | 21 / 24 / 21.5 / 26 / 23 | 20 / 26 / 19 / 27 / 21.5 |
| Europa | 2.5 / 8 / 4 / 70.5 / 55.5 | 38.5 / 29 / 33.5 / 37 / 43.5 | 40 / 29 / 34 / 37 / 45.5 |

The largest gap from the fair share falls from 14–42 points to 4–8 points.

**Europa is a knife edge for the scripted AI.** The five AIs play the same plan, so most of them finish within a turn of each other, and the first to finish wins.
A 1 % cost change could move one superpower's win share between 0 % and 87 %. Tuning win share directly did not converge, so Europa was tuned to make each
superpower's *mean finish turn* equal (all within 40.4–40.7, against 39.8–42.2 before), and win share then came out close to fair. Humans, who do not
all play the same plan, should feel this edge much less.

**Not done:** Pluto still reports only departure turns, not results per superpower; the RL env covers Phase 1 only, so the outer worlds are measured with the
scripted AI alone. The `ceres` and `europa` baselines were regenerated (goal timings moved); the other five baselines pass unchanged.

## Check at `RULES_VERSION` 14 (2026-12-03)

Nothing was changed; this records where balance stands and what blocks it.

**Phase 1 did not change.** All seven committed baselines pass (`baseline`, `baseline-5p`, `mars`, `titan`, `ceres`, `europa`, `pluto`), the RL env builds
and its tests pass. The five fine-tuned RL agents of section 2, re-evaluated on 100 held-out seeds (50000–50099) against easy USA:

| Superpower | RL median finish | RL mean ± 95 % CI | Scripted hard median (same seeds) |
|---|---:|---:|---:|
| China | **70.5** | 74.5 ± 3.4 | 79 |
| Private Consortium | 72 | 77.3 ± 4.2 | 77.5 |
| India | 73 | 80.8 ± 6.3 | 77 |
| USA | 76 | 78.0 ± 2.1 | 78.5 |
| EU | 77 | 79.5 ± 2.4 | 78 |

With the scripted hard AI the five are within 2 turns. With the RL agent China is 5–6 turns ahead of USA and EU: its one-turn construction bonus is worth most
to a player who builds without pauses. The Private Consortium agent was fine-tuned under the old +400/+40 bonus and only evaluated under the new one
(it was 69.5 before the cut), so its number is an estimate; a fresh fine-tune was started and stopped without a result.

**The outer-world scenarios are not balanced.** Scripted hard AI, 5 players, 200 games, `--seed 42`. A win counts for every player who finishes on the winning turn,
so rows add up to more than 100 % and the fair share is the row total divided by five:

| Mode | USA | China | EU | India | Private Consortium | Fair share |
|---|---:|---:|---:|---:|---:|---:|
| Europa | **0 %** | 15 % | **1 %** | **70 %** | **55 %** | 28 % |
| Ceres | 17 % | **37 %** | 28 % | 21 % | **10 %** | 23 % |
| Titan | **14 %** | 35 % | 32 % | **42 %** | 30 % | 31 % |
| Mars | 22 % | 34 % | 34 % | 21 % | 29 % | 32 % |

Europa at normal difficulty is the same (0 / 16 / 3 / 69 / 53 %). Pluto (which also covers Enceladus) is not measured per superpower: the sim reports only the departure turn.

Turning off one perk at a time (everything else unchanged, same games):

| Perk turned off | Europa result (USA / China / EU / India / PC) | Ceres result |
|---|---|---|
| none | 0 / 15.5 / 1 / 70 / 55 | 17 / 37 / 28 / 21 / 10.5 |
| India `europa_cost_permille_bonus` (940) | 4 / 32 / 5.5 / **11.5** / 79 | unchanged |
| PC `europa_radiolysis_permille` (1250) | 2 / 26 / 5 / 79 / **14** | unchanged |
| PC `starting_bonus` | 14.5 / 24 / 2 / 75.5 / 31 | 18.5 / 35.5 / 28 / 21.5 / 9 |
| India `build_cost_permille` (975) | 2 / 30 / 4.5 / **24** / 77 | 16.5 / 38.5 / 28 / 17 / 11.5 |
| China `build_turns_bonus` | 2 / **4** / 3 / 72.5 / 57 | 18 / 27.5 / 34 / 23.5 / 10 |
| China `ceres_build_turns_bonus` | unchanged | 18 / **26.5** / 34 / 23.5 / 10 |
| PC and USA `ceres_export_permille` | unchanged | **identical** |
| EU and USA `ceres_science_permille` | unchanged | **identical** |
| India `ceres_cost_permille_bonus` (950) | unchanged | 17.5 / 38.5 / 28.5 / 16 / 12 |

Trying smaller values instead of turning perks off moves the lead rather than removing it: India Europa discount 975 + PC radiolysis 1100 gives
7.5 / **62** / 11 / 57 / 37 (China's cheaper Ice Vault now decides), and PC radiolysis 1100 gives exactly the same games as 1000.

What this shows:

1. **The outer races are too tight to absorb perks.** Europa winners finish on turn 37–41 (p50 39, p90 41), Ceres on 29–38. Most perks either save a whole turn
   on the bottleneck goal (and then that superpower wins most games) or save nothing.
2. **Several new perks never take effect because of integer rounding.** Ceres needs 50 export at 10 per `BeltDrydock`: PC's +25 % gives 12, USA's +15 % gives 11,
   and both still need 5 turns. PC radiolysis at +10 % rounds to nothing.
3. **Some perks boost a goal that is not the bottleneck.** The USA and EU science perks on Ceres and Europa change nothing, because the science goal is met before the
   export goal and its global target is shared. USA and EU have no perk that helps in Europa, so they never win there.
4. **The general perks carry into every scenario** (China's construction turn, India's 2.5 % discount, PC's starting stock), so a superpower's outer-world strength is the
   sum of its general and local perks.

What a fix needs, in order:

1. Make every perk act on the goal that decides the race, and make its effect visible at the rules' granularity (for example +1 export per drydock instead of +25 %,
   or a target that a +25 % rate reaches a turn earlier).
2. Give the races more spread (for example random hazards with a bigger effect, or more steps to the bottleneck goal), so that one saved turn shifts the odds instead of deciding the game.
3. Then tune one perk at a time against a 5-player hard run per mode, with a target of every superpower within ±5 points of the fair share, and add 5-player
   baselines for Ceres, Europa and Pluto to the nightly job (the committed ones are 4 players, normal, so Private Consortium is never seated).
4. Add per-superpower results to the sim's Pluto mode, and extend the RL probe beyond Phase 1 if the scripted AI's routes on the outer worlds turn out to be far from optimal
   (the probe showed this for Phase 1).
5. Decide whether to trim China's construction bonus for skilled players (RL gap above). Human playtests should come first, because the scripted AI does not show the gap.

## 0. Changes made (`RULES_VERSION` 12, 2026-12-03)

**Hard AI learns the RL route (`AiParams::phase1_rush`, hard preset only).** Easy and normal are unchanged, so the committed 4-player baselines still pass.
The rush opening (until 8 mines and 4 habitats, at most 32 turns) lives off the starting life-support stock (a deficit is fixed only when a resource would run dry
within 12 turns), founds outposts towards mineral deposits, and builds mines first (Minerals are the first bottleneck), then habitats (Credits are the next one);
industry waits for the end of the opening, then the Mass Driver and Shipyard. It may order two more lunar builds a turn than before.
Two placement bugs that the rush exposed are fixed for it: a structure ordered this turn no longer counts for build range (the engine rejects such orders as `OutOfRange`),
and an exploration outpost no longer lands on the deposit it is reaching for. The opening never ends on affordability, so extra starting resources grow the economy
(an earlier version ended it at the first Factory, and then a bigger starting bonus made the AI *slower*).
China needed no special rule: once the AI builds continuously, China's one-turn construction bonus pays off by itself.

| Hard AI, 2 players (USA vs China, seed 42) | Before | After |
|---|---:|---:|
| Finish turn p50 / p90 | 95 / 127 (1000 games) | 78 / 115 (400 games) |
| Goal p50: closed loop / shield / mass driver / shipyard | 7 / 49 / 69 / 95 | 38 / 51 / 66 / 78 |
| Rejected orders | 287 in 117 837 | 18 in ~56 000 |

For comparison, the fine-tuned RL agent reaches the same goals at about 38 / 54 / 66 / 76.

**Private Consortium starting bonus +400 Credits / +40 Minerals → +250 / +20** (`data/superpowers.rs`; its Mars and Titan perks are unchanged).
With the old AI the bonus looked too strong; with the improved AI it is worth much less, so the cut is moderate.

| Hard vs hard, 300 seeds per pairing, both seat orders | Old AI, old bonus | New AI, old bonus | New AI, new bonus |
|---|---:|---:|---:|
| USA | 43.6 % | 50.1 % | 50.9 % |
| China | **34.4 %** | 47.8 % | 48.6 % |
| EU | 47.9 % | 48.2 % | 49.1 % |
| India | 55.2 % | 50.4 % | 51.1 % |
| Private Consortium | **68.8 %** | 53.4 % | 50.3 % |

5 players, hard, 1000 games: pioneer share 19 / 19 / 21 / 25 / 20 % (USA / China / EU / India / Consortium; it was 15 / 6 / 18 / 28 / 43 %).
India is at the edge of the ±5 % band; leave it until more data. The new 5-player hard baseline (`docs/balance/baseline-5p.json`, nightly) has every superpower's mean
finish turn at 75.

RL check of the cut (Private Consortium agent fine-tuned 200k PPO steps from the same USA agent under the new bonus, 100 held-out seeds vs easy USA):
stopped without a result. Before the cut the same setup gave a median finish of 69.5 (mean 73.3 ± 3.6),
against 75–76 for USA, EU and India; the agent trained before the cut, evaluated under the new bonus, finishes at 72 (see "Check at `RULES_VERSION` 14").

Golden hash `GOLDEN_SCRIPTED_GAME` updated to `13_770_232_214_394_259_746` (the rules version is part of the state hash); old saves are refused by design.

Still open: the normal AI has the same build-range bug (it occasionally orders a building next to an outpost ordered the same turn); it was left alone so the committed
baselines stay valid. Human playtests remain the real test.

## Summary of the measurement at `RULES_VERSION` 11

1. **Private Consortium is too strong.** It is the fastest superpower with both kinds of player: first finisher in 43 % of 5-player scripted games (fair share 20 %),
   69 % average head-to-head score, and the fastest RL median finish (turn 69.5). With the scripted AI it builds the Mass Driver about 20 turns earlier than the others.
   Its perks (more starting Credits, stronger propellant/reactor output) are the first thing to scale back.
2. **China is not weak; the scripted AI plays it badly.** It is last with the scripted AI (34 % head-to-head, 6 % pioneer share at 5 players)
   but ties for first with a fine-tuned RL agent (median turn 71). Buffing China from the scripted numbers would make it too strong for good players;
   the fix belongs in the AI (it does not exploit the one-turn construction bonus).
3. **USA, EU and India are close** (RL median 75–76), 4–6 turns behind the top two.
4. **The two players rank the superpowers differently**, so tuning against the scripted AI alone gives a wrong signal. The Stage 4 fairness check (`stage-4.md`)
   ran at 4 players, where seats take superpowers 0–3, so **Private Consortium was never in it**.
5. **The scripted AI is far from optimal.** The RL agent finishes Phase 1 about 27 turns earlier (median 76 vs 103 for scripted hard on the same seeds) by delaying
   the closed loop (turn ~37 instead of 7) and building the Mass Driver and Shipyard first. That route is open to human players too.

## 1. Scripted AI

### 5 players, hard (1000 games, `--seed 42`)

| Superpower | Pioneer share (fair 20 %) | Mean finish turn |
|---|---:|---:|
| USA | 15 % | 83 |
| China | **6 %** | 85 |
| EU | 18 % | 82 |
| India | 28 % | 84 |
| Private Consortium | **43 %** | 83 |

Mean finish turns differ by only 2–3 turns, but the pioneer race is decided by a turn or two, so a small edge becomes a large share.
At 2 players the sim seats USA against China: pioneer share 63 % vs 39 % (ties count for both).

### Head-to-head, hard vs hard (300 seeds per pairing, radius 24, both seat orders averaged)

Score = share of games won by finishing Phase 1 first (ties and no-finish games count ½). 50 % is even.

| Superpower | Average | vs USA | vs China | vs EU | vs India | vs Consortium |
|---|---:|---:|---:|---:|---:|---:|
| USA | 43.6 % | — | 61.5 % | 44.2 % | 36.5 % | 26.0 % |
| China | **34.4 %** | 38.5 % | — | 35.1 % | 28.2 % | 20.3 % |
| EU | 47.9 % | 55.8 % | 64.9 % | — | 41.1 % | 27.7 % |
| India | 55.2 % | 63.5 % | 71.8 % | 58.9 % | — | 31.7 % |
| Private Consortium | **68.8 %** | 74.0 % | 79.7 % | 72.2 % | 68.3 % | — |

Mirror matches score 43–49 % for seat 0, a small seat bias that the averaging removes.

## 2. RL agent

Setup: 2 players, radius 24, Phase 1, opponent scripted **easy** USA. Agent trained as USA (BC from scripted hard, 300k steps, then 1M PPO steps;
`rl/configs/phase1_bc.yaml`), then **fine-tuned 200k PPO steps as each superpower** (USA included, so all five get the same extra training).
Evaluated on 100 held-out seeds (50000–50099) with sampled actions; the scripted column is scripted hard playing that superpower against the same opponent and seeds.

| Superpower | RL median finish | RL mean ± 95 % CI | RL win rate | Scripted hard median |
|---|---:|---:|---:|---:|
| Private Consortium | **69.5** | 73.3 ± 3.6 | 100 % | **88.5** |
| China | **71** | 73.4 ± 2.5 | 100 % | 105 |
| India | 75 | 78.9 ± 4.9 | 100 % | 98 |
| USA | 76 | 77.6 ± 2.0 | 99 % | 101.5 |
| EU | 76 | 77.7 ± 1.7 | 100 % | 102 |

Before fine-tuning (the USA policy playing each superpower zero-shot, 50 seeds) the medians were 71 / 79 / 78.5 / 75.5 / 80.5 in the same order:
China gained the most from training as itself (−8 turns).

Goal completion, median turn (RL fine-tuned vs scripted hard):

| Superpower | Closed loop | Solar shield | Mass driver | Shipyard |
|---|---|---|---|---|
| Private Consortium | 37 / 7 | 49 / 45 | 60.5 / **58** | 69 / 88.5 |
| China | 38 / 7 | 53 / 50 | 63 / 80 | 71 / 105 |
| India | 37 / 7 | 53 / 46 | 64 / 74 | 74.5 / 98 |
| USA | 40 / 7 | 55 / 47.5 | 68 / 78 | 76 / 101.5 |
| EU | 38 / 7 | 54 / 47 | 67 / 77.5 | 76 / 102 |

## Limits

- One training seed per superpower; differences of 1–2 turns are noise, 4 or more are meaningful at these confidence intervals.
- RL trained and evaluated against **easy** only, 2 players, Phase 1 only. Mars and Titan are not covered by the RL probe.
- The RL agent ignores diplomacy and sabotage (it has no such actions), like the scripted AI.

## Suggested next steps (all three done in section 0)

1. ~~Scale back one Private Consortium perk at a time~~: starting bonus cut to +250 Credits / +20 Minerals.
2. ~~Teach the scripted AI to use China's construction bonus and the RL agent's goal order~~: `AiParams::phase1_rush` on the hard preset.
3. ~~Add a 5-player run to the nightly baseline~~: `docs/balance/baseline-5p.json` in `.github/workflows/balance.yml`.

## Reproduce

```bash
# 5-player and 2-player scripted sim
cargo run -p ad2028-sim --release -- --games 1000 --players 2,5 --difficulty hard --seed 42 --jobs auto
# head-to-head table (from rl/, extension built with `maturin develop --release`)
python scripts/superpower_pairs.py hard
# RL: BC + PPO as USA (~5 h on 16 threads), then per superpower: copy configs/phase1_bc.yaml with
# env.agent_superpower=<sp>, ppo.total_timesteps=200000, ppo.checkpoint_dir=checkpoints/ft, and run
python -m ad2028_rl.bc --config configs/phase1_bc.yaml
python -m ad2028_rl.train --config configs/phase1_bc.yaml --init-checkpoint checkpoints/bc_r24.pt
python -m ad2028_rl.train --config <sp config> --init-checkpoint checkpoints/ppo_usa_vs_easy_s42.pt
python -m ad2028_rl.eval --checkpoint checkpoints/ft/ppo_<sp>_vs_easy_s42.pt --games 100 --opponent easy \
  --scripted-baseline hard --sample --radius 24 --num-envs 16 --agent-sp <sp>
```

The eval command writes its raw report with `--out-json` (for this note: `rl/reports/eval_ft_<sp>.json`, which is gitignored and stays local).
