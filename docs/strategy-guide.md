# A.D. 2028 strategy guide

How to win each milestone, step by step. Numbers come from the rules tables at `RULES_VERSION` 15
(`crates/core/src/data/`) and from the opening the RL balance probe found, which the hard AI now plays
(`AiParams::phase1_rush`, see [the superpower balance note](balance/superpowers.md)). The ASI section and the
superpower table were checked at `RULES_VERSION` 21.

> **Status:** derived from the rules and AI self-play, **not yet confirmed by human playtests**. Treat it as a
> strong starting plan, not a proven one. When a rules table changes, check the numbers here.

## Core principles

1. **Minerals are the first bottleneck, Credits the second.** Early on you never lack food or air; you lack
   Minerals to build and Credits to pay for it. The winning opening is all economy.
2. **Live off the starting stock.** You start with 100 Oxygen, Water, Food and Energy, enough for roughly
   10–15 turns without building any life support. Use that window to expand, and add life support only when a
   resource is a few turns from zero.
3. **Range and vision.** You can build up to 3 hexes from a structure you own and see 4 hexes around it. Outposts
   are cheap stepping stones toward good deposits.
4. **Orders resolve at the same time for everyone.** If two players order a build on the same hex, the closer one
   gets it and the other pays nothing (ADR 0002). Don't race for a hex your rival is next to.
5. **The climate meter is shared.** Ignoring it hurts everyone. At climate level 2 Earth cargo gets weaker, so
   don't count on cargo late in the game.

## Phase 1: the Moon (four goals unlock Mars)

You start with 500 Credits, 240 Minerals and 50 Propellant.

### Step 1, turns 1–10: the mining rush

- Build **Regolith Mines** (30 Minerals / 30 Credits, +6 Minerals per turn) on every Minerals deposit within
  reach. Aim for 4 mines, then 6.
- Put **Outposts** (40 Minerals / 30 Credits, +3 Minerals per turn, no upkeep) toward the next deposits. The AI
  places about 8 of them early.
- Each mine uses 2 Energy. Your Base makes 10, so add a **Solar Array** (+10 Energy) when Energy goes negative.
  Put arrays on **peaks of eternal light**, where they produce double.
- Don't build Ice Miners, Electrolyzers or Greenhouses yet.

### Step 2, turns 10–30: Credits and life support

- Build **Habitats** (60 Minerals / 40 Credits, +12 Credits per turn), 2 and then 4. Each eats 3 Oxygen, 2 Water,
  3 Food and 2 Energy, which is why life support comes next.
- When a resource is about 10 turns from running out, fix it: **Ice Miner** on water ice in a dark crater
  (+8 Water), **Electrolyzer** (+6 Oxygen, +2 Propellant, uses 3 Water), **Greenhouse** (+6 Food).
- Keep expanding toward 8–10 mines.
- Use **Earth cargo** (80 Credits for 40 each of Oxygen, Water and Food, arriving after 2 turns) only in an
  emergency. Any cargo resets the 5-turn self-sufficiency count (Step 5).

### Step 3, turns 30–45: industry

- Build a **Factory** (100 Minerals / 80 Credits); you need it to make satellites.
- Build a **Launchpad** (80 Minerals / 100 Credits). It launches 1 satellite per turn; each launch costs
  20 Propellant and 20 Credits.
- Raise Habitats to 6 and Electrolyzers to 2; the Electrolyzers also supply Propellant for launches.

### Step 4: the Solar Shield goal

- Launch **Solar Shades** to L1 (70 Minerals / 60 Credits each). Each gives 2 units of shade.
- Your quota is the warming level divided by the number of players, rounded up. It rises over time, so build one
  or two extra shades ahead.
- Hold 100 % of your quota for **3 turns**. L1 has limited slots, shared round-robin by whoever has the fewest
  satellites, so launch early.

### Step 5: the Closed Loop goal

- Oxygen, Water, Food and Energy must all be positive for **5 turns in a row**, with no Earth cargo arriving.
- Before you start counting, check the projected balances in the HUD and add one extra producer of each.

### Step 6: the Mass Driver goal

- Build the **Mass Driver**: 480 Minerals / 600 Credits, 6 turns to build, 6 Energy per turn.
- It is the biggest single expense, so save for it. Once running it launches **3 satellites per turn** for just
  15 Energy each, which makes the next step much faster.

### Step 7: the Cislunar Shipyard goal

- Build the **Shipyard** (400 Minerals / 460 Credits, 5 turns).
- Launch **3 Shipyard Modules** (170 Minerals / 50 Propellant / 90 Credits each). Stock about 150 Propellant
  beforehand.

The scripted AI finishes all four goals around turn 70 in a 5-player game. The RL agent finishes in 72–77 turns
against one easy opponent.

## Phase 2: Mars

- **Launch:** the colony ship costs 180 Propellant and 180 Minerals and takes 6 turns. The first player to finish
  Phase 1 becomes the **Martian Pioneer**: the ship costs 25 % less and arrives 2 turns sooner.
- **Costs:** Mars buildings cost about 1.5× and take one extra turn.
- **Mars Foothold:** build Solar Arrays, an Ice Miner and a Greenhouse first, plus a **MOXIE Plant** (+8 Oxygen).
  Dust storms start after 6 turns and cut solar output to 50 % (regional) or 25 % (global). Build a
  **Geothermal Plant** (+18 Energy) or a **Reactor** (+24 Energy, burns lunar Helium-3) so you don't depend on
  the Sun.
- **Propellant Link:** each Mars Launchpad exports 12 propellant per turn toward a target of 100. Two launchpads
  fed by Sabatier Plants (+6 Propellant) finish it in about 4–5 turns.
- **Terraforming:** your own target is 90 atmosphere points, and all players together must also pass a shared
  target. Each Atmosphere Processor adds 6 per turn and each Orbital Mirror in Mars orbit adds 2. Three processors
  and two mirrors give 22 per turn, about 5 turns.
- If Mars life support is about to run out, send a **Mars supply pod**; it arrives after 3 turns.

## Phase 3: Titan

- **No solar:** the haze makes solar power useless. Use **Cryo Turbines** (+11 Energy, up to 1.75× during
  squalls), RTG Arrays and Reactors. Buildings cost about 1.75×.
- **Hydrocarbon Hub:** Methane Harvesters on hydrocarbon lakes produce Hydrocarbons; Tholin Refineries on dunes
  turn them into Minerals and Credits. Titan Spaceports export 12 per turn toward a target of 56, so two
  spaceports take about 3 turns.
- **Subsurface Ocean:** your own target is 36 science. Ocean Drills on cryo vents give 8 per turn, Aero Hubs 4 and
  Radar Orbiters 2. Two drills and one Aero Hub finish it in about 2 turns.
- **Cryo squalls** cut your vision by one hex; an active Radar Orbiter cancels this.

## Ceres scenario

- **Foothold:** Solar Concentrators (+11 Energy) and life support.
- **Belt Stepping Stone:** build a Brine Extractor on a brine deposit, then Belt Drydocks. Each drydock exports
  10 per turn toward a target of 50. Brine yield rises 35 % during vapour outgassing.
- **Prebiotic Survey:** your own target is 36 science. Organic Clay Labs give 7 per turn, Brine Extractors 5 and
  Dawn Surveyors 3.
- **Hazards:** debris showers raise Energy upkeep by 45 %; a Belt Beacon cuts that to 15 %. Keep spare power.

## Europa scenario (the longest race)

- **Shielded Sub-Ice Colony:** an Ice-Vault Habitat with positive life support. Radiolysis Collectors
  (+6 Oxygen, +3 Propellant, 40 % more during radiation storms) are the best source of air here.
- **Jovian Infrastructure:** the export target is **240** and each Jovian Launchpad exports only 8 per turn, so
  build **3–4 launchpads early**: they are the bottleneck. You also need a Tidal Harness, a Cryobot Dock and a
  Clipper Probe.
- **Ocean Life Search:** your own target is **500** science. Astrobiology Labs give 8 per turn, Cryobot Docks 6 and
  Clipper Probes 4. Two docks, three labs and one probe give about 40 per turn, about 13 turns.
- **Radiation storms** raise Energy upkeep by 55 %; a Jovian Relay removes 30 points of that.
- Europa is decided by money, not speed. Spend Credits on launchpads and labs before anything else.

## Pluto scenario

- **Kuiper Outpost:** keep life support positive without supply pods and survive a nitrogen freeze-out. Supply
  pods take 7 turns to arrive, so build reserves early.
- **Astrobiology Synthesis:** reach the Pluto research target. The earlier research pillars are already complete
  in this scenario.
- **Beyond the Solar System:** build the Interstellar Drydock (8 turns), deploy the SGL Precursor at Charon L1,
  then launch.
- **Costs** start at 1.25×, and each Kuiper Beacon or Charon Optical Relay lowers them, so build those first.

## ASI (optional rule and Crisis scenario)

ASI (artificial superintelligence) is off by default. It appears in two ways: as an **optional rule**
(`asi_enabled`) in any game, or as the standalone **ASI Crisis** scenario, where it is always on. Numbers come from
`crates/core/src/data/asi.rs`.

### How it works

- **Discovery.** A **Compute Core** (140 Minerals / 160 Credits, 3 turns, 8 Energy and 2 Water per turn, on plain or
  highland) adds 10 research per turn while its surface has no shortage. At 100 research you discover ASI, and every
  other player gets it 2–5 turns later anyway. So being first buys only a few turns of bonuses.
- **Bonuses once discovered** (they stay even if you later demolish your cores): +25 % industrial output, +15 %
  life support, +50 % science and terraforming, one turn off every build, satellites and ships 25 % cheaper, and
  one turn off every transit.
- **Uprising.** After a grace period, the ASI can rebel. Each turn it has a chance to do so, and **every operational
  Compute Core in the game, yours and your rivals', raises that chance**.

| | Grace after the first discovery | Chance per turn | Per core | Cap |
|---|---:|---:|---:|---:|
| Phase 1 (until someone finishes Phase 1) | 35 turns | 2.8 % | +0.5 points | 10 % |
| ASI Crisis and later phases | 5 turns | 5 % | +1 point | 18 % |

- **What an uprising does.** Earth is lost: no more Earth cargo (cargo in flight is cancelled), L1 power no longer
  earns Earth Credits, and your lunar Base earns half its Credits. Each of your bases then rolls to be captured at
  once: 22 % on the Moon (40 % with a Compute Core there), 12 % on Mars (24 % with a core); in Phase 1 the lunar
  chance is 8 % (18 % with a core). A captured base becomes part of a hostile ASI faction that builds, sabotages
  satellites and launches probes.

### What to do about it

1. **Cut communications the turn the uprising happens.** An open link to Earth adds 35 intrusion per turn to each of
   your bases, and a base is captured at 100, so it falls in 3 turns. **Cut Comms** costs nothing and resolves
   before every other order: cut the Earth link on every layer where you have a base, then every link to a captured
   base (40 intrusion per turn from the same layer, 20 from another). Once a base has no open links it is
   **air-gapped**, intrusion falls by 20 per turn, and it keeps a smaller bonus (+12 % industrial, +8 % life support,
   +25 % science).
2. **Stop relying on Earth before the grace period ends.** Get life support positive and stop ordering cargo, as you
   would for the Closed Loop goal. Credits from your Base and from L1 power will drop, so have Habitats and other local
   income ready.
3. **Think twice about keeping Compute Cores.** After discovery the bonuses no longer need them, while each core
   raises the uprising chance for everyone and almost doubles the capture chance of the base it sits on. Demolishing
   your core after discovery is usually safer; keep one only if you want the uprising sooner (see the Crisis below).
4. **Defend against probes.** ASI probes start at strength 100 and grow by 15 every 10 turns, up to 220. Each
   **Point Defense** (90 Minerals / 110 Credits, 2 turns, 4 Energy per turn) deals 35 damage to every probe that
   reaches its surface, each **Interceptor Satellite** (85 Minerals / 95 Credits, launched like any satellite, 2 Energy per turn) 30 at its orbit,
   and an **Intercept Probe** order (25 Propellant / 50 Credits) 60 to one probe in flight. Two Point Defenses and one
   interceptor stop an early probe on their own; later ones need intercept orders too.
5. **Strike captured bases.** A **Strike** (80 Minerals / 50 Propellant / 100 Credits, 1.5× from another layer) deals
   50 damage; a captured base has 100 integrity, so two strikes purge or reclaim it (reclaimed bases come back at 60
   integrity). Strike from the same layer when you can: it is cheaper and arrives in 2 turns instead of 5–9.

If the ASI captures every human base, everyone loses.

### ASI Crisis scenario

- **Start:** your Moon base begins with two Solar Arrays and an operational Compute Core, plus a ready-made Mars
  colony. Discovery comes about 10 turns in, then 5 turns of grace, then an uprising at 5 % or more per turn.
- **To win** you must, at the same time:
  1. reach **15 turns after the uprising**;
  2. have **all** your bases air-gapped and none of your team eliminated;
  3. own at least **2 defences** (Point Defenses and Interceptor Satellites added together);
  4. and the ASI must hold **no base off Earth, anywhere**, including your rivals' captured bases.
- **Every team that meets this on the same turn wins together.** The fourth condition means one player's lost base
  blocks everyone, so striking a rival's captured base helps you too. In a Crisis the uprising also starts the
  win clock, so keeping your starting core can make sense: it brings the uprising closer, at the cost of a 40 %
  instead of 22 % capture chance for your lunar base.
- **Order of play:** before the uprising, build the two Point Defenses and an Interceptor Satellite and stockpile
  Propellant and Credits for strikes and intercepts. The turn it happens, cut every link. Then purge captured bases,
  starting with those on your own layers, and keep life support positive without Earth until the 15 turns are up.
- With the scripted AI (normal, 5 players, seats rotated) about 58 % of seats win, and the share is within about
  3 points of fair for every superpower. In about one game in five the ASI captures every base and everyone loses
  (the 4-player baseline in [`balance/asi-baseline.json`](balance/asi-baseline.json)).

## Superpowers

| Superpower | Strength | How to use it |
|---|---|---|
| **USA** | Launches cost 20 % less; cheaper Mars ship and supplies; Europa is cheap for it | Get satellites up early: the shield and modules come sooner |
| **China** | Buildings finish one turn sooner but cost 2 % more; Mars and Titan construction is cheap for it | Rush mines and habitats; speed matters more than money, except on Europa |
| **EU** | Solar Arrays produce 25 % more; science bonuses on Ceres and Europa | Eternal-light peaks first; on Ceres lean on the science bonus, since building there is expensive for it |
| **India** | Earth cargo 30 % cheaper; Mars is very cheap for it | Use cheap cargo while the opening runs on starting stock; push Mars hard |
| **Private Consortium** | +250 Credits at the start; strong radiolysis on Europa and export on Ceres | Spend the starting cash at once on mines and outposts |

## Common mistakes

- Building life support on turn 1. It slows the economy for no gain.
- Ordering Earth cargo during the 5-turn self-sufficiency window, which resets the count.
- Too few shades. The quota keeps rising, so plan one or two extra.
- Starting the Mass Driver without the Energy for its upkeep of 6 per turn.
- Depending on solar power on Mars, where dust storms cut it, or on Titan and Europa, where it doesn't work.
- Building only one Jovian Launchpad on Europa.
