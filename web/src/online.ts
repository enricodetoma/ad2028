/**
 * Lobby and connection flows of online play (Stage 3 steps 3.14, 3.9): host a room, share the
 * invite link, join by code or `#room=CODE`, and resume after a reload with the stored tokens.
 */
import { byId, h, put } from './dom';
import { systemClock } from './host-coordinator';
import type { MessageKey, Translator } from './i18n';
import { GuestSession, HostSession, type LobbyState } from './net-session';
import { RelayClient, createRoom, relayBase, wsUrl, type RelayLink } from './relay-client';
import { getCloudSave, putCloudSave } from './cloud-save';
import { getSave, putSave } from './saves';
import type { VictoryModeKey } from './protocol';
import type { GameSession, Transport } from './session';
import type { ClientMsg } from '../../server/src/protocol';

const STORAGE_KEY = 'ad2028.online';
export const HOST_SAVE_SLOT = 'online-host';

interface HostRecord {
  role: 'host';
  room: string;
  hostToken: string;
  seatCount: number;
  aiLevel: 'easy' | 'normal' | 'hard';
  victoryMode: VictoryModeKey;
  asiEnabled?: boolean;
  timerSeconds: number | null;
  seed: string;
  radius: number;
}

interface GuestRecord {
  role: 'guest';
  room: string;
  seatToken?: string;
  name: string;
}

type Record = HostRecord | GuestRecord;

function load(): Record | undefined {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    return raw ? (JSON.parse(raw) as Record) : undefined;
  } catch {
    return undefined;
  }
}

function store(r: Record | undefined): void {
  try {
    if (r) localStorage.setItem(STORAGE_KEY, JSON.stringify(r));
    else localStorage.removeItem(STORAGE_KEY);
  } catch {
    // Storage blocked: online play works, it just cannot resume after a reload.
  }
}

export interface OnlineContext {
  tr(): Translator;
  makeTransport(): Transport;
  /** Shows the game for a session that is ready. */
  begin(session: GameSession): Promise<void>;
  banner(key: MessageKey | undefined): void;
}

const TIMERS: { value: string; seconds: number | null }[] = [
  { value: 'off', seconds: null },
  { value: '2', seconds: 120 },
  { value: '5', seconds: 300 },
  { value: '15', seconds: 900 },
  { value: 'day', seconds: 86_400 },
];

function randomSeed(): string {
  const words = new Uint32Array(2);
  crypto.getRandomValues(words);
  return ((BigInt(words[0] ?? 0) << 32n) | BigInt(words[1] ?? 0)).toString();
}

export function initOnline(ctx: OnlineContext): {
  fillSelects(): void;
  resume(): Promise<boolean>;
  joinFromHash(): boolean;
  leave(): void;
} {
  const hostDialog = byId<HTMLDialogElement>('host-dialog');
  const joinDialog = byId<HTMLDialogElement>('join-dialog');
  const lobbyDialog = byId<HTMLDialogElement>('lobby-dialog');
  let active: HostSession | GuestSession | undefined;

  const relayErrorKey = (code: string): MessageKey =>
    (code === 'relay.unreachable' ? 'error.relay.unreachable' : `error.${code}`) as MessageKey;

  function connectTo(room: string): (hello: () => ClientMsg) => RelayLink {
    return (hello) => new RelayClient({ url: wsUrl(relayBase(), room), hello });
  }

  function fillSelects(): void {
    const tr = ctx.tr();
    const diff = byId<HTMLSelectElement>('host-difficulty');
    const prev = diff.value || 'normal';
    put(
      diff,
      ...(['easy', 'normal', 'hard'] as const).map((k) =>
        h('option', { value: k, selected: k === prev }, tr.t(`newgame.difficulty.${k}`)),
      ),
    );
    const mode = byId<HTMLSelectElement>('host-mode');
    const prevM = mode.value || 'full_campaign';
    put(
      mode,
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
      ).map((k) => h('option', { value: k, selected: k === prevM }, tr.t(`newgame.mode.${k}`))),
    );
    const timer = byId<HTMLSelectElement>('host-timer');
    const prevT = timer.value || 'off';
    put(
      timer,
      ...TIMERS.map((t) =>
        h(
          'option',
          { value: t.value, selected: t.value === prevT },
          t.value === 'off'
            ? tr.t('host.timer_off')
            : t.value === 'day'
              ? tr.t('host.timer_day')
              : tr.t('host.timer_minutes', { minutes: Number(t.value) }),
        ),
      ),
    );
  }

  function renderLobby(session: HostSession | GuestSession, state: LobbyState, rec: Record): void {
    const tr = ctx.tr();
    const isHost = session instanceof HostSession;
    const link = `${location.origin}${location.pathname}#room=${rec.room}`;
    const rows = state.seats.map((s) => {
      const label =
        s.kind === 'host'
          ? tr.t('lobby.seat_host', { name: s.name || tr.t('player.name', { n: 1 }) })
          : s.kind === 'ai'
            ? tr.t('lobby.seat_ai')
            : s.kind === 'open'
              ? tr.t('lobby.seat_open')
              : s.name;
      const presence =
        s.kind === 'guest' || s.kind === 'host'
          ? ` · ${s.connected ? tr.t('lobby.connected') : tr.t('lobby.offline')}`
          : '';
      const controls =
        isHost && s.kind !== 'host' && state.status === 'lobby'
          ? h(
              'button',
              {
                type: 'button',
                class: 'secondary small',
                onclick: () => session.setSeat(s.seat, s.kind === 'ai' ? 'open' : 'ai'),
              },
              s.kind === 'ai'
                ? tr.t('lobby.make_open')
                : s.kind === 'guest'
                  ? tr.t('lobby.kick')
                  : tr.t('lobby.make_ai'),
            )
          : null;
      const teamSelect =
        isHost && state.status === 'lobby'
          ? h(
              'label',
              { class: 'inline' },
              tr.t('lobby.team'),
              h(
                'select',
                {
                  onchange: (e) => {
                    const v = (e.target as HTMLSelectElement).value;
                    session.setTeam(s.seat, v === '' ? null : Number(v));
                  },
                },
                h(
                  'option',
                  { value: '', selected: session.teamOf(s.seat) === null },
                  tr.t('lobby.team_none'),
                ),
                ...[1, 2, 3, 4].map((t) =>
                  h('option', { value: t, selected: session.teamOf(s.seat) === t }, String(t)),
                ),
              ),
            )
          : null;
      return h(
        'li',
        {},
        h('strong', {}, `${s.seat + 1}. `),
        label,
        presence,
        ' ',
        controls,
        ' ',
        teamSelect,
      );
    });
    put(
      byId('lobby-body'),
      h('h2', { id: 'lobby-title' }, tr.t('lobby.title')),
      h('p', {}, tr.t('lobby.room', { room: rec.room })),
      isHost &&
        h(
          'div',
          {},
          h(
            'label',
            {},
            tr.t('host.link'),
            h('input', { id: 'invite-link', readonly: true, value: link }),
          ),
          h(
            'button',
            {
              type: 'button',
              class: 'secondary',
              onclick: () => {
                void navigator.clipboard
                  ?.writeText(link)
                  .then(() => ctx.banner('host.copied' as MessageKey));
                byId<HTMLInputElement>('invite-link').select();
              },
            },
            tr.t('host.copy'),
          ),
        ),
      h('ul', { class: 'plain' }, ...rows),
      state.error !== undefined &&
        h('p', { class: 'error', role: 'alert' }, tr.t(relayErrorKey(state.error))),
      isHost
        ? h(
            'div',
            {},
            h('p', { class: 'muted' }, tr.t('host.start_hint')),
            h('p', { class: 'muted' }, tr.t('host.keep_open')),
            h(
              'button',
              {
                type: 'button',
                onclick: () => {
                  void session
                    .startGame()
                    .then(() => {
                      lobbyDialog.close();
                      return ctx.begin(session);
                    })
                    .catch(() => ctx.banner('error.engine.unexpected'));
                },
              },
              tr.t('host.start'),
            ),
          )
        : h('p', { class: 'muted' }, tr.t('lobby.waiting_host')),
      h(
        'button',
        { type: 'button', class: 'secondary', onclick: () => leave() },
        tr.t('lobby.close'),
      ),
    );
  }

  function showLobby(session: HostSession | GuestSession, rec: Record): void {
    active = session;
    session.onLobby((state) => {
      if (lobbyDialog.open) renderLobby(session, state, rec);
    });
    if (!lobbyDialog.open) lobbyDialog.showModal();
    // Render once more now that the dialog is open.
    session.onLobby((state) => {
      if (state.started && lobbyDialog.open) lobbyDialog.close();
    });
    const first: LobbyState = { seats: session.seats, status: session.roomStatus, started: false };
    renderLobby(session, first, rec);
    byId('btn-leave-online').hidden = false;
  }

  function newHost(rec: HostRecord): HostSession {
    return new HostSession({
      connect: connectTo(rec.room),
      hostToken: rec.hostToken,
      room: rec.room,
      transport: ctx.makeTransport(),
      clock: systemClock,
      seatCount: rec.seatCount,
      aiLevel: rec.aiLevel,
      timerSeconds: rec.timerSeconds,
      missedBeforeAi: 3,
      seed: rec.seed,
      radius: rec.radius,
      victoryMode: rec.victoryMode,
      ...(rec.asiEnabled !== undefined ? { asiEnabled: rec.asiEnabled } : {}),
      onSave: (save) => {
        void putSave(HOST_SAVE_SLOT, save).catch(() => undefined);
        // A second, encrypted copy on the relay (it stays blind to the content).
        void putCloudSave(relayBase(), rec.room, rec.hostToken, save).catch(() => undefined);
      },
    });
  }

  function newGuest(rec: GuestRecord): GuestSession {
    return new GuestSession({
      connect: connectTo(rec.room),
      name: rec.name,
      ...(rec.seatToken !== undefined ? { seatToken: rec.seatToken } : {}),
      onSeatToken: (token) => store({ ...rec, seatToken: token }),
    });
  }

  function watchGuest(session: GuestSession, rec: GuestRecord): void {
    showLobby(session, rec);
    void session.started().then(async () => {
      if (lobbyDialog.open) lobbyDialog.close();
      await ctx.begin(session);
      ctx.banner(undefined);
    });
  }

  function leave(): void {
    if (lobbyDialog.open) lobbyDialog.close();
    active?.close();
    active = undefined;
    store(undefined);
    byId('btn-leave-online').hidden = true;
  }

  byId('btn-host').addEventListener('click', () => {
    byId<HTMLInputElement>('host-seed').value ||= randomSeed();
    byId('host-error').hidden = true;
    hostDialog.showModal();
  });
  byId('host-cancel').addEventListener('click', () => hostDialog.close());
  byId('host-form').addEventListener('submit', (e) => {
    e.preventDefault();
    const seatCount = Math.max(
      2,
      Math.min(8, Number.parseInt(byId<HTMLInputElement>('host-seats').value, 10) || 3),
    );
    const seedText = byId<HTMLInputElement>('host-seed').value.trim();
    const timer = TIMERS.find((t) => t.value === byId<HTMLSelectElement>('host-timer').value);
    void createRoom(relayBase(), seatCount)
      .then(({ room, host_token }) => {
        const rec: HostRecord = {
          role: 'host',
          room,
          hostToken: host_token,
          seatCount,
          aiLevel: byId<HTMLSelectElement>('host-difficulty').value as HostRecord['aiLevel'],
          victoryMode: byId<HTMLSelectElement>('host-mode').value as VictoryModeKey,
          asiEnabled:
            byId<HTMLInputElement>('host-asi').checked ||
            byId<HTMLSelectElement>('host-mode').value === 'asi_crisis',
          timerSeconds: timer?.seconds ?? null,
          seed: /^\d+$/.test(seedText) ? seedText : randomSeed(),
          radius: 24,
        };
        store(rec);
        hostDialog.close();
        showLobby(newHost(rec), rec);
      })
      .catch(() => {
        const box = byId('host-error');
        box.hidden = false;
        box.textContent = ctx.tr().t('error.relay.unreachable');
      });
  });

  function openJoin(code = ''): void {
    byId<HTMLInputElement>('join-code').value = code;
    byId('join-error').hidden = true;
    joinDialog.showModal();
  }
  byId('btn-join').addEventListener('click', () => openJoin());
  byId('join-cancel').addEventListener('click', () => joinDialog.close());
  byId('join-form').addEventListener('submit', (e) => {
    e.preventDefault();
    const code = byId<HTMLInputElement>('join-code').value.trim().toUpperCase();
    const name = byId<HTMLInputElement>('join-name').value.trim();
    if (!/^[A-HJKMNP-Z2-9]{6}$/.test(code)) {
      const box = byId('join-error');
      box.hidden = false;
      box.textContent = ctx.tr().t('join.invalid_code');
      return;
    }
    const rec: GuestRecord = { role: 'guest', room: code, name };
    store(rec);
    joinDialog.close();
    watchGuest(newGuest(rec), rec);
  });
  byId('btn-leave-online').addEventListener('click', leave);

  return {
    fillSelects,
    leave,
    joinFromHash(): boolean {
      const m = /[#&]room=([A-Za-z0-9]{6})/.exec(location.hash);
      if (!m) return false;
      const code = (m[1] ?? '').toUpperCase();
      const stored = load();
      if (stored?.role === 'guest' && stored.room === code && stored.seatToken) {
        watchGuest(newGuest(stored), stored);
      } else {
        openJoin(code);
      }
      return true;
    },
    async resume(): Promise<boolean> {
      const rec = load();
      if (rec?.role !== 'host') return false;
      let save: string | undefined;
      try {
        save = await getSave(HOST_SAVE_SLOT);
      } catch {
        save = undefined;
      }
      if (save === undefined) {
        try {
          save = await getCloudSave(relayBase(), rec.room, rec.hostToken);
        } catch {
          save = undefined;
        }
      }
      const session = newHost(rec);
      active = session;
      byId('btn-leave-online').hidden = false;
      if (save === undefined) {
        showLobby(session, rec);
        return true;
      }
      // Wait for the relay to tell us who is in the room, then continue the saved game.
      await new Promise<void>((resolve) => {
        const timer = setTimeout(resolve, 4000);
        session.onLobby((s) => {
          if (s.seats.length > 0) {
            clearTimeout(timer);
            resolve();
          }
        });
      });
      try {
        const guests = session.seats.filter((s) => s.kind === 'guest').map((s) => s.seat);
        await session.resumeGame(save, guests);
        await ctx.begin(session);
        return true;
      } catch {
        ctx.banner('save.none');
        return false;
      }
    },
  };
}
