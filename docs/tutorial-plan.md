# Tutorial plan — development goals

## Status (2026-11-29)

**Done (goals T.1–T.6 and T.14):** a lesson card with the instruction, the reason and an optional hint; explanation steps that wait for "Got it"; seven lessons in a fixed
teaching order with summaries, completion marks and a "next lesson" button; tests that prove every lesson can be finished against the real engine.
**Partly done:** T.10 (tips for ten common refusals; none for shortages), T.11 (first-run offer and a link in the help dialog; no per-panel "?"), T.12 (live region, kept focus, 44 px targets, a keyboard-only test of the tour; no phone-width check).
**Not done (T.7–T.9, T.13):** lessons for the mass driver, the shield share, the shipyard, Mars and diplomacy (they need a way to start a lesson from a prepared state), and clarity playtests with real people.

> Why this document exists: the first tutorial was four terse one-line lessons that only said _what to click_. Players could not tell what the screen showed, what the
> goals were, why a building mattered, or what to do when an order was rejected. These goals make the tutorial a deliverable with its own acceptance criteria instead of
> a side effect of other stages.

## Principles

1. **Say what, why and how.** Every step has an instruction (what to do or look at), a reason (why it matters for winning) and, for steps that need an action, a hint the player can open.
2. **Name the interface exactly.** A text that mentions a button, panel or building uses the label shown in that language's UI (`Termina turno`, not "Fine turno").
3. **Never teach a number the rules can change.** Turns to hold a goal, modules required, build range, costs: they are `{placeholders}` filled from the engine's `rules()` (`lessonParams`).
4. **A step is done when the game state says so, not when the click happened.** Queuing a launch is not a launch; the step waits until the satellite is in flight.
5. **Handle failure.** The most common beginner failure is an order the colony cannot afford. The lesson says it can happen, what it looks like and what to do.
6. **No colour-only or sound-only teaching.** Highlights are outlines plus text; audio is never needed.
7. **Every lesson is finishable.** `web/src/lessons.test.ts` plays each lesson through the real engine; a lesson that cannot be completed fails CI.

## Goals

| #    | Goal                                                          | Status  | Needs     |
| ---- | ------------------------------------------------------------- | ------- | --------- |
| T.1  | Lesson card: instruction, reason, hint, progress, "Got it"    | done    | —         |
| T.2  | Orientation lesson "Reading the screen"                       | done    | T.1       |
| T.3  | Curriculum: ordered lessons, summaries, completion, next      | done    | T.1       |
| T.4  | Lessons "The four goals" and "Climate and the shield"         | done    | T.1       |
| T.5  | Integrity tests (finishable, numbers from rules, UI labels)   | done    | T.1       |
| T.6  | Rejection-aware steps for launches and Earth cargo            | done    | T.5       |
| T.7  | Scenario starting kits (start a lesson from a prepared state) | open    | an ADR    |
| T.8  | Lessons: mass driver, shield share, shipyard, Mars            | open    | T.7       |
| T.9  | Lessons: rivals and diplomacy; online play                    | open    | T.7       |
| T.10 | Reactive tips (rejections, shortages) outside the lessons     | partial | T.1       |
| T.11 | Contextual help per panel and a first-run offer               | partial | T.3       |
| T.12 | Touch, phone and screen-reader pass for the lessons           | partial | T.1       |
| T.13 | Clarity playtests with real people (en and it)                | open    | T.8, T.12 |
| T.14 | Text style guide and an automated check of quoted UI labels   | done    | T.5       |

### T.1–T.6 (done)

What exists: `Step` has `text`, `why` and `hint` locale keys; the condition `acknowledged` makes an explanation step wait for the "Got it, continue" button; `lessonParams` feeds
placeholders; `tutorial-card.ts` builds the card (title, "Step n of m", a `<progress>`, the instruction, "Why it matters", a hint toggle with `aria-expanded`, leave and next-lesson
buttons); `tutorial-progress.ts` remembers finished lessons in this browser only. Lessons, in order: _Reading the screen_, _First steps_, _Life support_, _The four goals_,
_Earth cargo_, _Your first launch_, _Climate and the shield_. Tests: scenario validity and both-language texts, every step has a reason and every action step a hint, highlighted
ids exist in `index.html`, every placeholder is provided by the rules, one acknowledgement moves exactly one step, progress storage survives corrupt data, every lesson is completed
against the engine, plus Playwright flows and axe checks of the card in `en` and `it`.

A defect this found: following the old "Your first launch" text, the launch order was rejected (`cannot_afford`) yet the lesson moved on and waited forever for a satellite. The lesson
now has a "confirm" step that only advances when the satellite is in flight, and the text says what the shade costs and what to do when the order is dropped.

### T.7 Scenario starting kits

- **Problem:** lessons about the mass driver (420 minerals, 6 turns), the shield (a fleet of satellites), the shipyard (350 minerals plus three modules) and Mars (only after Phase 1) take 100+ turns to
  reach from a standard start, which no lesson can ask of a beginner.
- **Work:** let a scenario start from a prepared state: extra starting stock, pre-built structures, a starting turn, and for Mars a finished Phase 1. The simplest honest design is a
  `GameSetup` kit (a table of stock and structures applied at turn 1, part of the state hash and the replay save), not a second save format. Needs an ADR, a `RULES_VERSION` bump and a
  golden-hash update; it must not change a standard game.
- **Acceptance:** a kit scenario replays bit-identically; old saves are refused as usual; standard games keep their hashes.

### T.8 Lessons that need a kit

- _Mass driver and goal 2:_ start with a factory, a launchpad and stock; build the driver, wait for it, see a launch get cheaper.
- _The shield:_ start with a launch capacity; launch shades until the share in the Goals panel reaches 100 % and hold it for the required turns.
- _Shipyard and finishing Phase 1:_ build the shipyard, launch the modules, see the Martian Pioneer flag.
- _Mars:_ the colony ship, arrival, the layer switch, the first Mars buildings and the foothold goal.
- **Acceptance:** each is added to `SCENARIOS`, has en and it texts with reasons and hints, and is completed by `lessons.test.ts`; the "The four goals" lesson links to them.

### T.9 Rivals, diplomacy and online play

- A lesson against an AI that accepts treaties: propose peace, see the answer, declare war, sabotage, gift Credits. The AI never proposes or declares today (`docs/stage-4-plan.md` 4.2), so the lesson uses what exists.
- An online lesson: host a room, share the invite link, ready up, what the turn timer does. It needs two seats, so it is a scripted loopback pair, not a browser pair.

### T.10 Reactive tips (partial)

- Done: ten common refusals (`cannot_afford`, `out_of_range`, `occupied`, `not_buildable`, `not_allowed_here`, `no_launcher`, `no_factory`, `launcher_busy`, `slots_full`, `lost_contest`) append a one-line "what to do" to the log entry (`tip.reject.*`, tested in both languages). Open: shortage tips, dismissing or switching tips off.

- When an order is rejected, the banner already names the reason; add a one-line "what to do" per reason code (`cannot_afford`: wait until the stock has grown, `out_of_range`: build an outpost first).
- When a shortage starts, point at the producer that fixes it. Tips are keyed, translated, dismissible and can be switched off in Settings.
- **Acceptance:** a test per reason code that the tip exists in both languages; no tip shown twice in a row.

### T.11 Contextual help and the first-run offer (partial)

- Done: a first visit offers the screen tour once (never again, even if storage is blocked); the help dialog links to the lessons. Open: the per-panel "?".

- A "?" on every panel that opens the lesson that teaches it.
- On a first visit (nothing in storage) offer "Reading the screen" once; never again after dismissal. Storage is a convenience only; the game works without it.

### T.12 Touch, phone and screen readers (partial)

- Done: the instruction is announced once per step through a polite live region, keyboard focus stays on the card when it is rebuilt, buttons are at least 44 px high, the whole screen tour is played with the keyboard in Playwright. Open: a 360 px layout check, a keyboard-only play of every lesson, a real screen-reader run.

- The card and the lesson list at 360 px width; targets at least 44 px; the highlight must not hide the instruction.
- Announce a step change to screen readers (`aria-live`), keep focus on the card's primary button, and play every lesson with the keyboard only (a Playwright spec).
- Respect `prefers-reduced-motion` for the highlight (already so) and the interface scale setting.

### T.13 Clarity playtests

- Five moderated sessions per language with people who have never seen the game, watching where they stop. No telemetry by default (`docs/stage-4-plan.md`, open question 4).
- **Acceptance (placeholders):** at least 4 of 5 finish lessons 1–3 without help; nobody is stuck on a step for more than two minutes; every point where two people stopped is fixed and re-tested.
- Findings and fixes go in `docs/playtests/tutorial.md`.

### T.14 Text style guide and label checks (done)

- Done: lesson texts refer to buttons, panels and buildings through `{ui_*}` and `{b_*}` placeholders filled from the active language (`tutorialLabels`), a test fails if a distinctive name is typed by hand, another renders every text in both languages with no placeholder left, and `docs/translating.md` has the style guide.

- A short guide in `docs/translating.md`: one instruction per step, at most two sentences plus the reason, imperative mood, exact UI labels, no numbers that the rules own.
- A test that every quoted building, panel and button name in a lesson text matches the locale label of the same language (this found the "Fine turno" / "Termina turno" mismatch by hand; a test should find it).

## Acceptance for the tutorial track

- [ ] T.7–T.14 done, or consciously dropped with a note here.
- [ ] A new player, in `en` and in `it`, goes from "Reading the screen" to a first launch without help (T.13).
- [ ] Every lesson is completed by `lessons.test.ts`, and the card passes axe in both languages.
- [ ] `AGENTS.md` §7 and this status block reflect reality.
