/**
 * Durable Object adapter around `RoomCore`: one object per room, WebSocket Hibernation API so idle
 * rooms cost nothing. It stores membership only (`RoomState`: token hashes, seats, status) and
 * never logs or inspects payloads.
 */
import { DurableObject } from 'cloudflare:workers';
import type { Env } from './env.ts';
import { LIMITS } from './protocol.ts';
import { RoomCore, newConn, type Conn, type Effect, type RoomState } from './room.ts';
import { deps } from './runtime.ts';

type Attachment = Conn;

export class RoomDO extends DurableObject<Env> {
  private core: RoomCore | undefined;

  private async ensureCore(): Promise<RoomCore | undefined> {
    if (this.core) return this.core;
    const state = await this.ctx.storage.get<RoomState>('state');
    if (!state) return undefined;
    const core = new RoomCore(state, deps);
    for (const ws of this.ctx.getWebSockets()) {
      const att = ws.deserializeAttachment() as Attachment | null;
      if (att) core.restore(att);
    }
    this.core = core;
    return core;
  }

  override async fetch(request: Request): Promise<Response> {
    const url = new URL(request.url);
    if (url.pathname === '/init' && request.method === 'POST') {
      if (await this.ctx.storage.get('state')) return new Response('exists', { status: 409 });
      const { code, seats } = (await request.json()) as { code: string; seats: number };
      const created = await RoomCore.create(code, seats, deps);
      if (!created) return new Response('bad seats', { status: 400 });
      await this.ctx.storage.put('state', created.state);
      await this.ctx.storage.setAlarm(Date.now() + LIMITS.roomTtlMs);
      return Response.json({ host_token: created.hostToken });
    }
    if (url.pathname === '/save') return this.saveEndpoint(request);
    if (request.headers.get('upgrade') !== 'websocket') {
      return new Response('expected websocket', { status: 426 });
    }
    if (!(await this.ensureCore())) return new Response('no such room', { status: 404 });
    const pair = new WebSocketPair();
    const [client, server] = [pair[0], pair[1]];
    this.ctx.acceptWebSocket(server);
    server.serializeAttachment(newConn(crypto.randomUUID(), Date.now()));
    return new Response(null, { status: 101, webSocket: client });
  }

  /**
   * Cloud save: an opaque blob (the client encrypts it with a key derived from the host token, which
   * never leaves the browser). Only the host token opens it; the blob dies with the room.
   */
  private async saveEndpoint(request: Request): Promise<Response> {
    const core = await this.ensureCore();
    if (!core) return new Response('no such room', { status: 404 });
    const token = request.headers.get('x-host-token') ?? '';
    if ((await deps.hash(token)) !== core.state.hostTokenHash) {
      return new Response('forbidden', { status: 403 });
    }
    if (request.method === 'GET') {
      const blob = await this.ctx.storage.get<string>('save');
      return blob === undefined ? new Response('none', { status: 404 }) : new Response(blob);
    }
    if (request.method === 'PUT') {
      const body = await request.text();
      if (body.length > LIMITS.saveBytes) return new Response('too large', { status: 413 });
      await this.ctx.storage.put('save', body);
      return new Response(null, { status: 204 });
    }
    return new Response('method not allowed', { status: 405 });
  }

  override async webSocketMessage(ws: WebSocket, message: string | ArrayBuffer): Promise<void> {
    const core = await this.ensureCore();
    if (!core) return;
    const conn = ws.deserializeAttachment() as Attachment;
    const raw = typeof message === 'string' ? message : new TextDecoder().decode(message);
    const effects = await core.handle(conn, raw);
    ws.serializeAttachment(conn);
    await this.dispatch(effects);
    await this.persist(core);
  }

  override async webSocketClose(ws: WebSocket, code: number): Promise<void> {
    const core = await this.ensureCore();
    const conn = ws.deserializeAttachment() as Attachment | null;
    if (core && conn) {
      await this.dispatch(core.disconnect(conn));
      await this.persist(core);
    }
    try {
      ws.close(code === 1005 || code === 1006 ? 1000 : code);
    } catch {
      // Already closed.
    }
  }

  override async webSocketError(ws: WebSocket): Promise<void> {
    await this.webSocketClose(ws, 1011);
  }

  override async alarm(): Promise<void> {
    const core = await this.ensureCore();
    if (!core || core.expired(Date.now())) {
      for (const ws of this.ctx.getWebSockets()) ws.close(1001, 'expired');
      await this.ctx.storage.deleteAll();
      this.core = undefined;
      return;
    }
    await this.ctx.storage.setAlarm(Date.now() + LIMITS.roomTtlMs);
  }

  private async persist(core: RoomCore): Promise<void> {
    if (core.takeDirty()) await this.ctx.storage.put('state', core.state);
  }

  private async dispatch(effects: Effect[]): Promise<void> {
    if (effects.length === 0) return;
    const byId = new Map<string, WebSocket>();
    for (const ws of this.ctx.getWebSockets()) {
      const att = ws.deserializeAttachment() as Attachment | null;
      if (att) byId.set(att.id, ws);
    }
    for (const e of effects) {
      const ws = byId.get(e.conn);
      if (!ws) continue;
      try {
        if (e.msg) ws.send(JSON.stringify(e.msg));
        if (e.close) ws.close(1008, 'closed by relay');
      } catch {
        // The peer is gone; the close handler will clean up.
      }
    }
  }
}
