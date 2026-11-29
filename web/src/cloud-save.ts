/**
 * Cloud saves (Stage 3 step 3.15). The host encrypts its save (AES-GCM, key derived from the host
 * token with HKDF) before sending it, so the relay stores an opaque blob and stays blind and
 * rule-free. Anyone without the host token can neither read nor undetectably alter it.
 */

const TEXT = new TextEncoder();

function b64(bytes: Uint8Array): string {
  let s = '';
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s);
}

function unb64(text: string): Uint8Array<ArrayBuffer> {
  const s = atob(text);
  const out = new Uint8Array(new ArrayBuffer(s.length));
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}

async function keyFor(hostToken: string, usage: KeyUsage[]): Promise<CryptoKey> {
  const base = await crypto.subtle.importKey('raw', TEXT.encode(hostToken), 'HKDF', false, [
    'deriveKey',
  ]);
  return crypto.subtle.deriveKey(
    {
      name: 'HKDF',
      hash: 'SHA-256',
      salt: TEXT.encode('ad2028-cloud-save'),
      info: TEXT.encode('v1'),
    },
    base,
    { name: 'AES-GCM', length: 256 },
    false,
    usage,
  );
}

/** `v1.<nonce>.<ciphertext>` (base64). */
export async function encryptSave(hostToken: string, save: string): Promise<string> {
  const nonce = crypto.getRandomValues(new Uint8Array(12));
  const key = await keyFor(hostToken, ['encrypt']);
  const data = await crypto.subtle.encrypt({ name: 'AES-GCM', iv: nonce }, key, TEXT.encode(save));
  return `v1.${b64(nonce)}.${b64(new Uint8Array(data))}`;
}

/** Throws if the blob was altered, is malformed, or the token is wrong. */
export async function decryptSave(hostToken: string, blob: string): Promise<string> {
  const [version, nonce, data] = blob.split('.');
  if (version !== 'v1' || !nonce || !data) throw new Error('cloud-save.bad_format');
  const key = await keyFor(hostToken, ['decrypt']);
  const plain = await crypto.subtle.decrypt(
    { name: 'AES-GCM', iv: unb64(nonce) },
    key,
    unb64(data),
  );
  return new TextDecoder().decode(plain);
}

export async function putCloudSave(
  base: string,
  room: string,
  hostToken: string,
  save: string,
  fetchImpl: typeof fetch = fetch,
): Promise<void> {
  const res = await fetchImpl(`${base}/api/rooms/${room}/save`, {
    method: 'PUT',
    headers: { 'x-host-token': hostToken, 'content-type': 'text/plain' },
    body: await encryptSave(hostToken, save),
  });
  if (!res.ok) throw new Error(`cloud-save ${res.status}`);
}

/** The decrypted save, or `undefined` when none is stored. */
export async function getCloudSave(
  base: string,
  room: string,
  hostToken: string,
  fetchImpl: typeof fetch = fetch,
): Promise<string | undefined> {
  const res = await fetchImpl(`${base}/api/rooms/${room}/save`, {
    headers: { 'x-host-token': hostToken },
  });
  if (res.status === 404) return undefined;
  if (!res.ok) throw new Error(`cloud-save ${res.status}`);
  return decryptSave(hostToken, await res.text());
}
