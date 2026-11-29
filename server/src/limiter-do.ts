/** Per-IP token bucket for room creation (one object per client address, in memory only). */
import { DurableObject } from 'cloudflare:workers';
import type { Env } from './env.ts';

const DEFAULT_BURST = 5;
const REFILL_PER_MINUTE = 5;

export class LimiterDO extends DurableObject<Env> {
  private tokens: number | undefined;
  private ts = Date.now();

  override async fetch(): Promise<Response> {
    const now = Date.now();
    const burst = Number(this.env.ROOM_CREATE_BURST ?? DEFAULT_BURST);
    this.tokens = Math.min(
      burst,
      (this.tokens ?? burst) + ((now - this.ts) / 60_000) * REFILL_PER_MINUTE,
    );
    this.ts = now;
    if (this.tokens < 1) return new Response('limited', { status: 429 });
    this.tokens -= 1;
    return new Response('ok');
  }
}
