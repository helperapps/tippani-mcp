// Chrome native messaging's framing: a 4-byte length (this machine's byte order: little-endian on every platform
// Chrome runs on) and a UTF-8 JSON message. The local socket between the two processes uses the same framing.

/** Chrome → helper messages may be up to 64 MiB; helper → Chrome up to 1 MB (paged answers stay far below). */
export const MAX_MESSAGE = 64 * 1024 * 1024;

export function encode(msg: unknown): Uint8Array {
  const body = new TextEncoder().encode(JSON.stringify(msg));
  const out = new Uint8Array(4 + body.length);
  new DataView(out.buffer).setUint32(0, body.length, true);
  out.set(body, 4);
  return out;
}

/** Feeds chunks as they arrive (split or joined anyhow); calls `onMessage` for each whole message. Throws on a bad one. */
export function decoder(onMessage: (m: unknown) => void, max = MAX_MESSAGE): (chunk: Uint8Array) => void {
  let buf = new Uint8Array(0);
  return (chunk) => {
    const next = new Uint8Array(buf.length + chunk.length);
    next.set(buf);
    next.set(chunk, buf.length);
    buf = next;
    while (buf.length >= 4) {
      const n = new DataView(buf.buffer, buf.byteOffset, 4).getUint32(0, true);
      if (n > max) throw new Error(`message too large (${n} bytes)`);
      if (buf.length < 4 + n) break;
      const body = buf.subarray(4, 4 + n);
      buf = buf.slice(4 + n);
      onMessage(JSON.parse(new TextDecoder().decode(body)));
    }
  };
}
