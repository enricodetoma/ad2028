/**
 * Relay Worker: creates rooms and routes WebSockets to the room's Durable Object. It holds no
 * game logic. Browsers must come from an allowed origin; room creation is rate limited per IP.
 */
import { originAllowed, type Env } from './env.ts';
import { LIMITS } from './protocol.ts';
import { isRoomCode, randomRoomCode } from './room.ts';
import { corsHeaders, randomInt } from './runtime.ts';

export { RoomDO } from './room-do.ts';
export { LimiterDO } from './limiter-do.ts';

function json(body: unknown, status: number, origin: string | null): Response {
  return Response.json(body, { status, headers: corsHeaders(origin) });
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    const origin = request.headers.get('origin');

    if (url.pathname === '/api/health') return new Response('ok');

    if (url.pathname === '/api/rooms') {
      if (request.method === 'OPTIONS') {
        return new Response(null, {
          status: originAllowed(origin, env) ? 204 : 403,
          headers: corsHeaders(originAllowed(origin, env) ? origin : null),
        });
      }
      if (request.method !== 'POST') return new Response('method not allowed', { status: 405 });
      if (!originAllowed(origin, env)) return json({ code: 'relay.bad_origin' }, 403, null);
      const ip = request.headers.get('cf-connecting-ip') ?? 'unknown';
      const limiter = env.LIMITER.get(env.LIMITER.idFromName(ip));
      if ((await limiter.fetch('https://limiter/')).status === 429) {
        return json({ code: 'relay.rate_limited' }, 429, origin);
      }
      let seats = 4;
      try {
        const body = (await request.json()) as { seats?: unknown };
        if (typeof body.seats === 'number') seats = body.seats;
      } catch {
        // Empty body: default seat count.
      }
      if (!Number.isInteger(seats) || seats < LIMITS.minSeats || seats > LIMITS.maxSeats) {
        return json({ code: 'relay.bad_message' }, 400, origin);
      }
      for (let attempt = 0; attempt < 5; attempt++) {
        const code = randomRoomCode(randomInt);
        const stub = env.ROOMS.get(env.ROOMS.idFromName(code));
        const res = await stub.fetch('https://room/init', {
          method: 'POST',
          body: JSON.stringify({ code, seats }),
        });
        if (res.status === 409) continue;
        if (!res.ok) break;
        const { host_token } = (await res.json()) as { host_token: string };
        return json({ room: code, host_token }, 201, origin);
      }
      return json({ code: 'relay.bad_message' }, 500, origin);
    }

    const sv = /^\/api\/rooms\/([A-Z0-9]{6})\/save$/.exec(url.pathname);
    if (sv) {
      const code = sv[1] ?? '';
      if (request.method === 'OPTIONS') {
        return new Response(null, {
          status: originAllowed(origin, env) ? 204 : 403,
          headers: {
            ...corsHeaders(originAllowed(origin, env) ? origin : null),
            'access-control-allow-methods': 'GET, PUT, OPTIONS',
            'access-control-allow-headers': 'content-type, x-host-token',
          },
        });
      }
      if (!isRoomCode(code) || !originAllowed(origin, env)) {
        return new Response('forbidden', { status: 403 });
      }
      const res = await env.ROOMS.get(env.ROOMS.idFromName(code)).fetch(
        new Request('https://room/save', request),
      );
      return new Response(res.body, {
        status: res.status,
        headers: {
          ...corsHeaders(origin),
          'access-control-allow-methods': 'GET, PUT, OPTIONS',
          'access-control-allow-headers': 'content-type, x-host-token',
        },
      });
    }

    const m = /^\/api\/rooms\/([A-Z0-9]{6})\/ws$/.exec(url.pathname);
    if (m) {
      const code = m[1] ?? '';
      if (!isRoomCode(code)) return new Response('no such room', { status: 404 });
      if (!originAllowed(origin, env)) return new Response('bad origin', { status: 403 });
      if (request.headers.get('upgrade') !== 'websocket') {
        return new Response('expected websocket', { status: 426 });
      }
      return env.ROOMS.get(env.ROOMS.idFromName(code)).fetch(request);
    }

    return new Response('not found', { status: 404 });
  },
} satisfies ExportedHandler<Env>;
