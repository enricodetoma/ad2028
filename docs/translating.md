# Translating A.D. 2028

`locales/en.json` is the source of truth; every other file must have exactly the same keys and the same `{placeholders}`.
`npm run check:locales` (also in CI) fails on a missing or extra key, a different placeholder set, and a plural block that lacks a
category the language needs.

## Adding a language

1. Copy `locales/en.json` to `locales/<code>.json` and translate the values (never the keys).
2. Import it in `web/src/i18n.ts`, add it to `MESSAGES` and `LOCALES`, and give it a `lang.name.<code>` entry in every locale file.
3. Run `cd web && npm run check:locales && npm test`. No other code changes are needed.

## Rules

- Keys are `domain.thing.aspect`. Names of game content follow the core's stable keys mechanically:
  `building.<key>.name|desc`, `goal.<key>.*`, `resource.<key>`, `orbit.<node>.name`, `satellite.<kind>.name`, `superpower.<key>.*`,
  `reject.<reason>`, `event.<type>`, `relation.<key>`, `treaty.<key>`, `error.<code>`.
- Plurals use the ICU subset `{count, plural, one {# turn} other {# turns}}`; provide every category your language uses
  (`Intl.PluralRules`), and `other` always. `#` is the formatted number.
- Never build a sentence from translated fragments; keep the whole sentence in one message with placeholders.
- Numbers, dates and units are formatted by `Intl`, not written into messages.
- Keep game terms consistent (glossary below) and short enough for buttons: test with the pseudo-locale.

## Lesson texts (tutorial)

Tutorial lessons (`tutorial.<lesson>.<step>`, `…_why`, `…_hint`) follow a few extra rules; see `docs/tutorial-plan.md`.

- One instruction per step, at most two sentences, then a separate reason (`_why`) saying why it matters for winning. Imperative mood ("Press", not "You should press").
- **Never type the name of a button, panel or building.** Use the placeholders `{ui_end_turn}`, `{ui_build}`, `{ui_colony}`, `{ui_goals}`, `{ui_climate}`, `{ui_orbit}`, `{ui_rivals}`, `{ui_hex}`,
  `{ui_orders}`, `{ui_request_cargo}`, `{ui_queue_launch}`, `{b_solar_array}`, `{b_electrolyzer}`, `{b_greenhouse}`, `{b_factory}`, `{b_launchpad}`, `{b_solar_shade}`; they are filled with the
  label shown in the active language, so the text can never disagree with the screen. A test fails if a distinctive name is typed by hand. Write the surrounding words so that they work
  with any label ("the {ui_build} panel", "pannello {ui_build}"); in Italian drop the article before a building placeholder ("Scegli {b_factory}").
- Numbers that the rules own (turns to hold a goal, modules required, build range, costs) are placeholders filled from the engine: `{loop_turns}`, `{hold_turns}`, `{modules}`, `{range}`, `{driver_turns}`,
  `{cargo_delay}`, `{shade_minerals}`, `{shade_credits}`. Do not write them as digits.
- A step that needs an action also needs a hint (`_hint`) the player can open; every step needs a reason. Tests enforce both.

## Pseudo-locale

Open the game with `?pseudo=1` (for example `http://localhost:5173/?pseudo=1`): every message is accented and padded by 40 %, so
hardcoded text (unaccented) and overflowing layouts are easy to spot. The Playwright suite checks that no raw key shows on any screen
in `en`, `it` and the pseudo-locale.

## Glossary (English → Italian)

| English            | Italiano              |
| ------------------ | --------------------- |
| Moon base / colony | base lunare / colonia |
| Mass driver        | mass driver           |
| Lagrange point L1  | punto di Lagrange L1  |
| Shade (satellite)  | schermo (solare)      |
| Shipyard           | cantiere              |
| Outpost            | avamposto             |
| Cargo (from Earth) | cargo (dalla Terra)   |
| Anomaly            | anomalia              |
| Martian Pioneer    | Pioniere marziano     |
| Turn / End turn    | turno / Termina turno |
| Seat               | posto                 |
