/** Bindings and variables of the relay Worker (see `wrangler.jsonc`). */
export interface Env {
  ROOMS: DurableObjectNamespace;
  LIMITER: DurableObjectNamespace;
  /** Comma-separated origins allowed to open sockets and create rooms. */
  ALLOWED_ORIGINS: string;
  /** "1" in local development: also allow http://localhost:* and http://127.0.0.1:*. */
  ALLOW_LOCALHOST?: string;
  /** Rooms one address may create in a burst (default 5, refilled at 5 per minute). */
  ROOM_CREATE_BURST?: string;
}

export function originAllowed(
  origin: string | null,
  env: Pick<Env, 'ALLOWED_ORIGINS' | 'ALLOW_LOCALHOST'>,
): boolean {
  if (origin === null) return false;
  const allowed = env.ALLOWED_ORIGINS.split(',').map((s) => s.trim());
  if (allowed.includes(origin)) return true;
  return env.ALLOW_LOCALHOST === '1' && /^http:\/\/(localhost|127\.0\.0\.1)(:\d+)?$/.test(origin);
}
