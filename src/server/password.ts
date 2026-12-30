// Password and session-token hashing with the runtime's own crypto.
const hex = (bytes: ArrayBuffer | Uint8Array) => Array.from(new Uint8Array(bytes), (b) => b.toString(16).padStart(2, "0")).join("");
const bytes = (text: string) => new TextEncoder().encode(text);

export const randomHex = (length: number) => hex(crypto.getRandomValues(new Uint8Array(length)));

export const sha256 = async (text: string) => hex(await crypto.subtle.digest("SHA-256", bytes(text)));

/** PBKDF2 with SHA-256 at 100,000 rounds, which is the most Workers allows. */
export async function hashPassword(password: string, salt: string): Promise<string> {
  const key = await crypto.subtle.importKey("raw", bytes(password), "PBKDF2", false, ["deriveBits"]);
  return hex(await crypto.subtle.deriveBits({ name: "PBKDF2", hash: "SHA-256", salt: bytes(salt), iterations: 100_000 }, key, 256));
}

/** Compares without stopping at the first difference. Both are hex digests of the same length. */
export function sameHash(a: string, b: string): boolean {
  let different = a.length ^ b.length;
  for (let i = 0; i < a.length; i++) different |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return different === 0;
}
