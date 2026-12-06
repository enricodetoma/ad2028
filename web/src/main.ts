import './style.css';
import { LIMITS } from './core';
import { byId, h } from './dom';
import { GameScreen } from './game-ui';
import {
  LOCALES,
  createTranslator,
  isLocale,
  pickLocale,
  type Locale,
  type MessageKey,
  type Translator,
} from './i18n';
import type { GameConfig, SeatConfig, SuperpowerKey, VictoryModeKey } from './protocol';
import { SUPERPOWER_KEYS } from './protocol';
import { SCENARIOS, nextScenario } from './scenarios';
import {
  TutorialRunner,
  lessonParams,
  tutorialLabels,
  type Scenario,
  type Snapshot,
  type Step,
} from './tutorial';
import { buildTutorialCard } from './tutorial-card';
import { loadCompleted, markCompleted, markOffered, wasOffered } from './tutorial-progress';
import { AUTOSAVE_SLOT, StorageError, getSave, putSave } from './saves';
import { Sfx } from './audio';
import { Music } from './music';
import { initOnline } from './online';
import { clampSettings, loadSettings, saveSettings } from './settings';
import { LocalSession, loopbackTransport, workerTransport, type Transport } from './session';

const U64_MAX = 2n ** 64n - 1n;
const DEFAULTS = { opponents: 3, radius: 24, difficulty: 'easy' as SeatConfig };
const LANG_STORAGE_KEY = 'ad2028.lang';

function storedLocale(): Locale | undefined {
  try {
    const value = localStorage.getItem(LANG_STORAGE_KEY);
    return isLocale(value) ? value : undefined;
  } catch {
    return undefined;
  }
}

function storeLocale(locale: Locale): void {
  try {
    localStorage.setItem(LANG_STORAGE_KEY, locale);
  } catch {
    // Private mode or blocked storage: the language simply is not remembered.
  }
}

function parseSeed(text: string): bigint | undefined {
  if (!/^\d+$/.test(text.trim())) return undefined;
  const value = BigInt(text.trim());
  return value <= U64_MAX ? value : undefined;
}

function randomSeed(): bigint {
  const words = new Uint32Array(2);
  crypto.getRandomValues(words);
  return (BigInt(words[0] ?? 0) << 32n) | BigInt(words[1] ?? 0);
}

function clampInt(text: string, min: number, max: number, fallback: number): number {
  const n = Number.parseInt(text, 10);
  return Number.isFinite(n) ? Math.max(min, Math.min(max, n)) : fallback;
}

function readHash(): { seed: string; opponents: number; radius: number } {
  const params = new URLSearchParams(location.hash.replace(/^#/, ''));
  return {
    // No seed in the URL: every new game gets a fresh random map.
    seed: params.get('seed') ?? randomSeed().toString(),
    opponents: clampInt(
      params.get('opponents') ?? '',
      1,
      LIMITS.maxPlayers - 1,
      DEFAULTS.opponents,
    ),
    radius: clampInt(
      params.get('radius') ?? '',
      LIMITS.minRadius,
      LIMITS.maxRadius,
      DEFAULTS.radius,
    ),
  };
}

/** Engine in a module worker when possible (keeps the UI responsive during AI turns). */
function makeTransport(): Transport {
  try {
    return workerTransport(
      new Worker(new URL('./game-worker.ts', import.meta.url), { type: 'module' }),
    );
  } catch {
    return loopbackTransport();
  }
}

async function main(): Promise<void> {
  const pseudo = new URLSearchParams(location.search).has('pseudo');
  let tr: Translator = createTranslator(storedLocale() ?? pickLocale(navigator.languages), {
    pseudo,
  });

  const langSelect = byId<HTMLSelectElement>('lang');
  const newGame = byId<HTMLDialogElement>('new-game-dialog');
  const orbitDialog = byId<HTMLDialogElement>('orbit-dialog');
  let orbit: { dispose(): void } | undefined;

  let tutorial: TutorialRunner | undefined;
  let tutorialStep: { step: Step | null; index: number; total: number } | undefined;
  let tutorialParams: Record<string, number> = {};
  let hintOpen = false;
  /** What the runner can see right now; refreshed after every game update. */
  let snapshot: Snapshot | undefined;

  /** True while a lesson is being abandoned, so that leaving is not recorded as finishing. */
  let leavingTutorial = false;

  function leaveTutorial(): void {
    leavingTutorial = true;
    tutorial?.skip();
    leavingTutorial = false;
    tutorial = undefined;
    tutorialStep = undefined;
    renderTutorial();
  }

  function renderTutorial(): void {
    const box = byId('tutorial');
    const t = tutorialStep;
    box.hidden = !tutorial || !t;
    if (!tutorial || !t) return;
    const id = tutorial.scenario.id;
    // Rebuilding the card removes the button that was pressed: keep keyboard focus inside the card.
    const hadFocus = box.contains(document.activeElement);
    box.replaceChildren(
      ...buildTutorialCard(
        tr,
        {
          lessonTitle: tr.t(`tutorial.${id as 'basics'}.title`),
          index: t.index,
          total: t.total,
          step: t.step,
          params: tutorialParams,
          hintOpen,
          nextTitle: nextScenario(id)
            ? tr.t(`tutorial.${nextScenario(id)?.id as 'basics'}.title`)
            : undefined,
        },
        {
          onAck: () => {
            if (snapshot) tutorial?.acknowledge(snapshot);
          },
          onToggleHint: () => {
            hintOpen = !hintOpen;
            renderTutorial();
          },
          onLeave: leaveTutorial,
          onNext: () => {
            const next = nextScenario(id);
            if (next) startTutorial(next);
          },
          onList: () => {
            leaveTutorial();
            openLessonList();
          },
        },
      ),
    );
    if (hadFocus) box.querySelector<HTMLElement>('button')?.focus();
    // Screen readers hear the new instruction once per step, not the whole card on every update.
    const stepKey = `${id}:${t.index}`;
    if (stepKey !== announcedStep) {
      announcedStep = stepKey;
      byId('tutorial-live').textContent = t.step
        ? tr.t(t.step.text, { ...tutorialLabels(tr), ...tutorialParams })
        : tr.t('tutorial.done');
    }
  }

  let announcedStep = '';
  let offerOpen = false;

  /** The first-run offer: shown once, never again after it was shown or the tour was taken. */
  function renderOffer(): void {
    const box = byId('tutorial-offer');
    box.hidden = !offerOpen;
    if (!offerOpen) return;
    box.replaceChildren(
      h('span', {}, tr.t('tutorial.offer')),
      h(
        'button',
        {
          type: 'button',
          onclick: () => {
            offerOpen = false;
            renderOffer();
            startTutorial(SCENARIOS[0] as Scenario);
          },
        },
        tr.t('tutorial.offer_start'),
      ),
      h(
        'button',
        {
          type: 'button',
          class: 'secondary',
          onclick: () => {
            offerOpen = false;
            renderOffer();
          },
        },
        tr.t('tutorial.offer_dismiss'),
      ),
    );
  }

  let settings = loadSettings();
  const sfx = new Sfx(settings);
  const music = new Music(settings);
  const applyScale = (): void => {
    document.documentElement.style.fontSize = `${settings.scale}%`;
  };
  applyScale();

  const screen = new GameScreen(tr, {
    onSound: (name) => sfx.play(name),
    onLayerChange: (layer) => music.setLayer(layer),
    onUpdate: (view, draft, kindSelected) => {
      snapshot = { view, draft, kindSelected };
      tutorial?.update(snapshot);
    },
    onTurnResolved: async (session) => {
      // Only single-player games autosave here; an online host autosaves from its own session.
      if (!(session instanceof LocalSession)) return;
      try {
        await putSave(AUTOSAVE_SLOT, await session.save());
      } catch {
        screen.showBanner('error.storage');
      }
    },
    onOpenOrbit: (view) => void openOrbit(view),
  });
  screen.setMapOptions(settings);

  function applyTranslations(): void {
    document.documentElement.lang = tr.locale;
    document.title = tr.t('app.title');
    for (const node of document.querySelectorAll<HTMLElement>('[data-i18n]')) {
      node.textContent = tr.t(node.dataset['i18n'] as MessageKey);
    }
    for (const node of document.querySelectorAll<HTMLElement>('[data-i18n-aria-label]')) {
      node.setAttribute('aria-label', tr.t(node.dataset['i18nAriaLabel'] as MessageKey));
    }
    langSelect.replaceChildren(
      ...LOCALES.map((code) =>
        h('option', { value: code, selected: code === tr.locale }, tr.t(`lang.name.${code}`)),
      ),
    );
    fillNewGameSelects();
    online.fillSelects();
    screen.setTranslator(tr);
    renderTutorial();
    renderOffer();
  }

  function fillNewGameSelects(): void {
    const diff = byId<HTMLSelectElement>('ng-difficulty');
    const prevDiff = diff.value || DEFAULTS.difficulty;
    diff.replaceChildren(
      ...(['easy', 'normal', 'hard'] as const).map((k) =>
        h('option', { value: k, selected: k === prevDiff }, tr.t(`newgame.difficulty.${k}`)),
      ),
    );
    const sp = byId<HTMLSelectElement>('ng-superpower');
    const prevSp = sp.value || 'auto';
    sp.replaceChildren(
      h('option', { value: 'auto', selected: prevSp === 'auto' }, tr.t('newgame.superpower_auto')),
      ...SUPERPOWER_KEYS.map((k) =>
        h('option', { value: k, selected: k === prevSp }, tr.t(`superpower.${k}.name`)),
      ),
    );
    const mode = byId<HTMLSelectElement>('ng-mode');
    const prevMode = mode.value || 'full_campaign';
    mode.replaceChildren(
      ...(
        [
          'grand_campaign',
          'full_campaign',
          'mars_scenario',
          'ceres_scenario',
          'europa_scenario',
          'pluto_scenario',
          'titan_scenario',
          'asi_crisis',
          'phase1_only',
        ] as const
      ).map((k) => h('option', { value: k, selected: k === prevMode }, tr.t(`newgame.mode.${k}`))),
    );
  }

  function ngError(key: MessageKey | undefined): void {
    const box = byId('ng-error');
    box.hidden = key === undefined;
    box.textContent = key === undefined ? '' : tr.t(key);
  }

  function readConfig(): GameConfig | undefined {
    const seed = parseSeed(byId<HTMLInputElement>('ng-seed').value);
    if (seed === undefined) {
      ngError('error.invalid_seed');
      return undefined;
    }
    const opponents = clampInt(
      byId<HTMLInputElement>('ng-opponents').value,
      1,
      LIMITS.maxPlayers - 1,
      DEFAULTS.opponents,
    );
    const radius = clampInt(
      byId<HTMLInputElement>('ng-radius').value,
      LIMITS.minRadius,
      LIMITS.maxRadius,
      DEFAULTS.radius,
    );
    const level = byId<HTMLSelectElement>('ng-difficulty').value as SeatConfig;
    const chosen = byId<HTMLSelectElement>('ng-superpower').value;
    const mode = byId<HTMLSelectElement>('ng-mode').value as VictoryModeKey;
    const asiChecked = byId<HTMLInputElement>('ng-asi').checked || mode === 'asi_crisis';
    const players = opponents + 1;
    const config: GameConfig = {
      seed: seed.toString(),
      radius,
      players,
      seats: ['human', ...Array.from({ length: opponents }, () => level)],
      victory_mode: mode,
      ...(asiChecked ? { asi_enabled: true } : {}),
      ...(mode === 'mars_scenario' ? { kit: 'mars_start' } : {}),
      ...(mode === 'titan_scenario' ? { kit: 'titan_start' } : {}),
      ...(mode === 'ceres_scenario' ? { kit: 'ceres_start' } : {}),
      ...(mode === 'europa_scenario' ? { kit: 'europa_start' } : {}),
      ...(mode === 'pluto_scenario' ? { kit: 'pluto_start' } : {}),
      ...(mode === 'asi_crisis' ? { kit: 'asi_crisis' } : {}),
    };
    if (chosen !== 'auto') {
      config.superpowers = [
        chosen as SuperpowerKey,
        ...Array.from({ length: opponents }, () => null),
      ];
    }
    return config;
  }

  let lastSession: LocalSession | undefined;

  async function begin(make: (t: Transport) => Promise<LocalSession>): Promise<boolean> {
    online.leave();
    const transport = makeTransport();
    try {
      const session = await make(transport);
      lastSession = session;
      await screen.start(session);
      screen.showBanner(undefined);
      return true;
    } catch (e) {
      transport.close();
      screen.showEngineError(e);
      return false;
    }
  }

  async function startNew(config: GameConfig): Promise<boolean> {
    const ok = await begin((t) => LocalSession.create(t, config));
    if (ok) {
      history.replaceState(
        null,
        '',
        `#seed=${config.seed}&opponents=${config.players - 1}&radius=${config.radius}`,
      );
      try {
        await putSave(AUTOSAVE_SLOT, await currentSave());
      } catch {
        // The first autosave is best effort.
      }
    }
    return ok;
  }

  async function currentSave(): Promise<string> {
    if (!lastSession) {
      // An online game: only the host saves, and it does so automatically after every turn.
      screen.showBanner('net.host_saves');
      throw new StorageError();
    }
    return lastSession.save();
  }

  async function loadFromText(text: string): Promise<void> {
    const ok = await begin((t) => LocalSession.load(t, text));
    if (ok) screen.showBanner('save.loaded', 'ok');
  }

  async function openOrbit(view: NonNullable<GameScreen['currentView']>): Promise<void> {
    byId('orbit-note').textContent = tr.t('orbit.view_loading');
    orbitDialog.showModal();
    try {
      const mod = await import('./orbit-view');
      if (!mod.webglAvailable()) {
        byId('orbit-note').textContent = tr.t('orbit.view_unavailable');
        return;
      }
      byId('orbit-note').textContent = '';
      orbit = mod.createOrbitView(byId('orbit-canvas'), view, (n) => tr.t(`orbit.${n}.name`));
    } catch (e) {
      console.error(e);
      byId('orbit-note').textContent = tr.t('orbit.view_unavailable');
    }
  }
  orbitDialog.addEventListener('close', () => {
    orbit?.dispose();
    orbit = undefined;
  });
  byId('orbit-close').addEventListener('click', () => orbitDialog.close());

  const online = initOnline({
    tr: () => tr,
    makeTransport,
    begin: async (session) => {
      lastSession = undefined;
      await screen.start(session);
      screen.showBanner(undefined);
    },
    banner: (key) => screen.showBanner(key, 'ok'),
  });
  online.fillSelects();

  // ---- menu -----------------------------------------------------------------
  const initial = readHash();
  byId<HTMLInputElement>('ng-seed').value = initial.seed;
  byId<HTMLInputElement>('ng-opponents').value = String(initial.opponents);
  byId<HTMLInputElement>('ng-radius').value = String(initial.radius);

  const helpDialog = byId<HTMLDialogElement>('help-dialog');
  byId('btn-help').addEventListener('click', () => helpDialog.showModal());
  byId('help-close').addEventListener('click', () => helpDialog.close());
  const settingsDialog = byId<HTMLDialogElement>('settings-dialog');
  const setSound = byId<HTMLInputElement>('set-sound');
  const setMusic = byId<HTMLInputElement>('set-music');
  const setVolume = byId<HTMLInputElement>('set-volume');
  const setScale = byId<HTMLInputElement>('set-scale');
  const setPerspective = byId<HTMLInputElement>('set-perspective');
  const setGrid = byId<HTMLInputElement>('set-grid');
  const setTerrainTextures = byId<HTMLInputElement>('set-terrain-textures');
  const readSettings = (): void => {
    settings = clampSettings({
      sound: setSound.checked,
      music: setMusic.checked,
      volume: Number(setVolume.value),
      scale: Number(setScale.value),
      perspective: setPerspective.checked,
      grid: setGrid.checked,
      terrainTextures: setTerrainTextures.checked,
    });
    saveSettings(settings);
    screen.setMapOptions(settings);
    sfx.update(settings);
    music.update(settings);
    applyScale();
  };
  byId('btn-settings').addEventListener('click', () => {
    setSound.checked = settings.sound;
    setMusic.checked = settings.music;
    setVolume.value = String(settings.volume);
    setScale.value = String(settings.scale);
    setPerspective.checked = settings.perspective;
    setGrid.checked = settings.grid;
    setTerrainTextures.checked = settings.terrainTextures;
    settingsDialog.showModal();
  });
  for (const el of [
    setSound,
    setMusic,
    setVolume,
    setScale,
    setPerspective,
    setGrid,
    setTerrainTextures,
  ]) {
    el.addEventListener('input', readSettings);
  }
  setSound.addEventListener('change', () => sfx.play('click'));
  byId('settings-close').addEventListener('click', () => settingsDialog.close());

  byId('btn-new').addEventListener('click', () => {
    ngError(undefined);
    newGame.showModal();
  });
  byId('ng-cancel').addEventListener('click', () => newGame.close());
  byId('ng-random').addEventListener('click', () => {
    byId<HTMLInputElement>('ng-seed').value = randomSeed().toString();
  });
  byId('new-game-form').addEventListener('submit', (e) => {
    e.preventDefault();
    const config = readConfig();
    if (!config) return;
    void startNew(config).then((ok) => {
      if (ok) newGame.close();
      else ngError('error.game.invalid_config');
    });
  });
  const tutorialDialog = byId<HTMLDialogElement>('tutorial-dialog');
  function startTutorial(scenario: Scenario): void {
    tutorialDialog.close();
    leaveTutorial();
    void startNew(scenario.config).then(async (ok) => {
      if (!ok) return;
      try {
        tutorialParams = lastSession ? lessonParams(await lastSession.rules()) : {};
      } catch {
        tutorialParams = {};
      }
      hintOpen = false;
      const runner = new TutorialRunner(scenario, {
        onStep: (step, index, total) => {
          hintOpen = false;
          tutorialStep = { step, index, total };
          if (step === null && !leavingTutorial) markCompleted(scenario.id);
          renderTutorial();
        },
      });
      tutorial = runner;
      renderTutorial();
      if (snapshot) runner.update(snapshot);
    });
  }
  function openLessonList(): void {
    const done = loadCompleted();
    byId('tutorial-list').replaceChildren(
      ...SCENARIOS.map((sc, i) =>
        h(
          'button',
          { type: 'button', class: 'build-btn lesson-btn', onclick: () => startTutorial(sc) },
          h(
            'span',
            { class: 'lesson-main' },
            h('strong', {}, `${i + 1}. ${tr.t(`tutorial.${sc.id as 'basics'}.title`)}`),
            h('span', { class: 'muted' }, tr.t(`tutorial.${sc.id as 'basics'}.summary`)),
          ),
          done.has(sc.id)
            ? h('span', { class: 'lesson-done' }, `✓ ${tr.t('tutorial.completed')}`)
            : '',
        ),
      ),
    );
    tutorialDialog.showModal();
  }
  byId('btn-tutorial').addEventListener('click', openLessonList);
  byId('help-tutorial').addEventListener('click', () => {
    byId<HTMLDialogElement>('help-dialog').close();
    openLessonList();
  });
  if (!wasOffered() && loadCompleted().size === 0) {
    markOffered();
    offerOpen = true;
    renderOffer();
  }
  byId('tutorial-cancel').addEventListener('click', () => tutorialDialog.close());
  byId('btn-continue').addEventListener('click', () => {
    void (async () => {
      try {
        const text = await getSave(AUTOSAVE_SLOT);
        if (text === undefined) screen.showBanner('save.none');
        else await loadFromText(text);
      } catch {
        screen.showBanner('error.storage');
      }
    })();
  });
  byId('btn-save').addEventListener('click', () => {
    void (async () => {
      try {
        await putSave(AUTOSAVE_SLOT, await currentSave());
        screen.showBanner('save.saved', 'ok');
      } catch {
        screen.showBanner('error.storage');
      }
    })();
  });
  byId('btn-export').addEventListener('click', () => {
    void (async () => {
      try {
        const text = await currentSave();
        const url = URL.createObjectURL(new Blob([text], { type: 'application/json' }));
        const a = h('a', {
          href: url,
          download: `ad2028-turn-${screen.currentView?.turn ?? 0}.json`,
        });
        a.click();
        URL.revokeObjectURL(url);
      } catch (e) {
        screen.showEngineError(e);
      }
    })();
  });
  byId('btn-import').addEventListener('click', () => byId<HTMLInputElement>('import-file').click());
  byId<HTMLInputElement>('import-file').addEventListener('change', (e) => {
    const file = (e.target as HTMLInputElement).files?.[0];
    if (!file) return;
    void file.text().then((text) => loadFromText(text));
    (e.target as HTMLInputElement).value = '';
  });
  langSelect.addEventListener('change', () => {
    if (!isLocale(langSelect.value)) return;
    tr = createTranslator(langSelect.value, { pseudo });
    storeLocale(tr.locale);
    applyTranslations(); // never touches game state
  });

  applyTranslations();

  // Online first: an invite link, or a host returning to its room.
  if (online.joinFromHash()) return;
  if (await online.resume()) return;

  // Resume the autosave if there is one, otherwise start a default game right away.
  let resumed = false;
  try {
    const text = await getSave(AUTOSAVE_SLOT);
    if (text !== undefined) {
      resumed = await begin((t) => LocalSession.load(t, text));
    }
  } catch {
    resumed = false;
  }
  if (!resumed) {
    const seed = parseSeed(initial.seed) ?? randomSeed();
    await startNew({
      seed: seed.toString(),
      radius: initial.radius,
      players: initial.opponents + 1,
      seats: ['human', ...Array.from({ length: initial.opponents }, () => DEFAULTS.difficulty)],
    });
  }
}

void main();
