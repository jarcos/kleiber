/** Default 1 MiB ceiling on decoded OSC 52 clipboard payloads (matches tmux `input-buffer-size`). */
export const DEFAULT_MAX_OSC52_BYTES = 1_048_576;

/** Valid xterm OSC 52 selection target flags (`Pc` in `OSC 52 ; Pc ; Pd ST`). */
const VALID_OSC52_TARGETS = /^[cpqs0-7]*$/;

/** Strict RFC 4648 padded base64 grammar (non-empty, length divisible by 4). */
const STRICT_BASE64 =
  /^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{4}|[A-Za-z0-9+/]{3}=|[A-Za-z0-9+/]{2}==)$/;

const UTF8_FATAL_DECODER = new TextDecoder("utf-8", { fatal: true });

/**
 * Decodes an xterm OSC 52 payload (`<selection>;<base64>`) received from
 * `Terminal.parser.registerOscHandler(52, ...)`.
 *
 * Security invariants:
 * - Write-only: clipboard read queries (`?`) are always ignored (`null`).
 * - Bounded: payloads whose decoded byte length exceeds `maxBytes` are rejected
 *   before allocating or decoding the byte buffer.
 * - Strict: empty writes, unknown targets, invalid base64, and invalid UTF-8
 *   byte sequences return `null` without touching the host clipboard.
 */
export function decodeOsc52Write(
  oscData: string,
  maxBytes: number = DEFAULT_MAX_OSC52_BYTES,
): string | null {
  if (maxBytes <= 0) {
    return null;
  }
  const sep = oscData.indexOf(";");
  if (sep === -1) {
    return null;
  }

  const target = oscData.slice(0, sep);
  if (!VALID_OSC52_TARGETS.test(target)) {
    return null;
  }

  const rawPayload = oscData.slice(sep + 1);
  // Reject huge raw inputs in O(1) before running line-break removal or regexes
  // (4/3 base64 expansion + generous allowance for 76-col CRLF wraps).
  const maxEncodedBudget = Math.ceil(maxBytes / 3) * 4 + Math.ceil(maxBytes / 32) + 16;
  if (rawPayload.length === 0 || rawPayload.length > maxEncodedBudget) {
    return null;
  }

  const cleaned = rawPayload.replace(/[\r\n]/g, "");
  if (cleaned === "" || cleaned === "?" || cleaned.trim() === "?") {
    return null;
  }

  if (cleaned.length % 4 !== 0 || !STRICT_BASE64.test(cleaned)) {
    return null;
  }

  const padding = cleaned.endsWith("==") ? 2 : cleaned.endsWith("=") ? 1 : 0;
  const decodedByteLength = (cleaned.length / 4) * 3 - padding;
  if (decodedByteLength > maxBytes) {
    return null;
  }

  const binary = atob(cleaned);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) {
    bytes[i] = binary.charCodeAt(i);
  }

  try {
    return UTF8_FATAL_DECODER.decode(bytes);
  } catch {
    return null;
  }
}
