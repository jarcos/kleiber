import { describe, expect, it } from "vitest";
import {
  DEFAULT_MAX_OSC52_BYTES,
  decodeOsc52Write,
} from "./terminalClipboard";

function toBase64Utf8(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let binary = "";
  for (const byte of bytes) {
    binary += String.fromCharCode(byte);
  }
  return btoa(binary);
}

describe("decodeOsc52Write", () => {
  it("decodes tmux (empty target) and explicit TUI clipboard targets", () => {
    const encoded = toBase64Utf8("cargo test --lib");
    expect(decodeOsc52Write(`;${encoded}`)).toBe("cargo test --lib");
    expect(decodeOsc52Write(`c;${encoded}`)).toBe("cargo test --lib");
    expect(decodeOsc52Write(`pc;${encoded}`)).toBe("cargo test --lib");
    expect(decodeOsc52Write(`s0;${encoded}`)).toBe("cargo test --lib");
  });

  it("preserves multi-line selections, accents, and emoji", () => {
    const sample = "Línea 1: café con leche 🚀\nLínea 2: niño — 日本語 ✨\n";
    expect(decodeOsc52Write(`;${toBase64Utf8(sample)}`)).toBe(sample);
  });

  it("tolerates RFC 4648 line breaks inside base64 payloads", () => {
    const sample = "First line of output\nSecond line of output";
    const b64 = toBase64Utf8(sample);
    const wrapped = `${b64.slice(0, 12)}\r\n${b64.slice(12, 24)}\n${b64.slice(24)}`;
    expect(decodeOsc52Write(`c;${wrapped}`)).toBe(sample);
  });

  it("ignores OSC 52 clipboard read requests", () => {
    expect(decodeOsc52Write("c;?")).toBeNull();
    expect(decodeOsc52Write(";?")).toBeNull();
    expect(decodeOsc52Write("p;?")).toBeNull();
    expect(decodeOsc52Write("c; ? ")).toBeNull();
  });

  it("ignores malformed sequences, unknown targets, empty writes, invalid base64, and non-UTF-8 bytes", () => {
    expect(decodeOsc52Write("")).toBeNull();
    expect(decodeOsc52Write("SGVsbG8=")).toBeNull();
    expect(decodeOsc52Write("c;")).toBeNull();
    expect(decodeOsc52Write(";")).toBeNull();
    expect(decodeOsc52Write("z;SGVsbG8=")).toBeNull();
    expect(decodeOsc52Write("clipboard;SGVsbG8=")).toBeNull();
    expect(decodeOsc52Write("c;not-valid-base64!")).toBeNull();
    expect(decodeOsc52Write("c;abc")).toBeNull();
    expect(decodeOsc52Write("c;ab=c")).toBeNull();
    expect(decodeOsc52Write("c;====")).toBeNull();
    // 0xFF 0xFE is invalid UTF-8
    expect(decodeOsc52Write(`c;${btoa("\xff\xfe")}`)).toBeNull();
  });

  it("enforces the decoded byte cap before decoding oversized payloads", () => {
    expect(DEFAULT_MAX_OSC52_BYTES).toBe(1_048_576);
    const exact = "a".repeat(64); // 1 '=' padding
    const twoPad = "a".repeat(61); // 2 '==' padding
    const noPad = "a".repeat(63); // 0 padding
    const over = "a".repeat(65);
    const hugeRaw = "A".repeat(200);
    expect(decodeOsc52Write(`c;${toBase64Utf8(exact)}`, 64)).toBe(exact);
    expect(decodeOsc52Write(`c;${toBase64Utf8(twoPad)}`, 64)).toBe(twoPad);
    expect(decodeOsc52Write(`c;${toBase64Utf8(noPad)}`, 64)).toBe(noPad);
    expect(decodeOsc52Write(`c;${toBase64Utf8(over)}`, 64)).toBeNull();
    expect(decodeOsc52Write(`c;${hugeRaw}`, 16)).toBeNull();
    expect(decodeOsc52Write(`c;${toBase64Utf8("x")}`, 0)).toBeNull();
  });
});
