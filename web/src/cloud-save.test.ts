import { describe, expect, it } from 'vitest';
import { decryptSave, encryptSave, getCloudSave, putCloudSave } from './cloud-save';

describe('cloud save encryption', () => {
  it('round-trips and never contains the plaintext', async () => {
    const blob = await encryptSave('host-token-1', 'ad2028-save 3\nsetup 1 24 2');
    expect(blob.startsWith('v1.')).toBe(true);
    expect(blob).not.toContain('ad2028-save');
    expect(await decryptSave('host-token-1', blob)).toBe('ad2028-save 3\nsetup 1 24 2');
  });

  it('uses a fresh nonce each time', async () => {
    expect(await encryptSave('t', 'x')).not.toBe(await encryptSave('t', 'x'));
  });

  it('refuses a wrong token, a tampered blob and malformed input', async () => {
    const blob = await encryptSave('right', 'secret');
    await expect(decryptSave('wrong', blob)).rejects.toThrow();
    const [v, n, d] = blob.split('.');
    const flipped = `${v}.${n}.${d?.slice(0, -4)}AAAA`;
    await expect(decryptSave('right', flipped)).rejects.toThrow();
    await expect(decryptSave('right', 'garbage')).rejects.toThrow('bad_format');
  });

  it('talks to the relay with the host token and decrypts what it gets back', async () => {
    const store = new Map<string, string>();
    const fake = (async (url: string, init?: RequestInit) => {
      const headers = init?.headers as Record<string, string>;
      if (headers['x-host-token'] !== 'tok') return new Response('forbidden', { status: 403 });
      if (init?.method === 'PUT') {
        store.set(url, String(init.body));
        return new Response(null, { status: 204 });
      }
      const v = store.get(url);
      return v === undefined ? new Response('none', { status: 404 }) : new Response(v);
    }) as unknown as typeof fetch;
    expect(await getCloudSave('http://r', 'ABC234', 'tok', fake)).toBeUndefined();
    await putCloudSave('http://r', 'ABC234', 'tok', 'my save', fake);
    expect([...store.values()][0]).not.toContain('my save');
    expect(await getCloudSave('http://r', 'ABC234', 'tok', fake)).toBe('my save');
    await expect(getCloudSave('http://r', 'ABC234', 'bad', fake)).rejects.toThrow('403');
  });
});
