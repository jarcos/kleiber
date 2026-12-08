// @vitest-environment node
import { execFileSync, spawnSync } from "node:child_process";
import { readFileSync, rmSync, statSync, writeFileSync, chmodSync, existsSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { build as viteBuild } from "vite";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

const root = resolve(__dirname, "../..");
const read = (path: string) => readFileSync(join(root, path), "utf8");
const tauri = JSON.parse(read("src-tauri/tauri.conf.json"));
const version: string = tauri.version;

describe("macOS bundle configuration", () => {
  it("keeps native file drag-and-drop on so drops never navigate the webview", () => {
    expect(tauri.app.windows[0].dragDropEnabled).toBe(true);
  });

  it("uses an identifier that does not collide with the .app bundle extension", () => {
    expect(tauri.identifier).toBe("dev.kleiber.desktop");
  });

  it("bundles a DMG with hardened runtime and committed entitlements", () => {
    expect(tauri.bundle.targets).toEqual(["app", "dmg"]);
    expect(tauri.bundle.macOS.hardenedRuntime).toBe(true);
    expect(existsSync(join(root, "src-tauri", tauri.bundle.macOS.entitlements))).toBe(true);
  });

  it("allows the Apple Events used to open external terminals", () => {
    expect(read("src-tauri/Entitlements.plist")).toContain(
      "com.apple.security.automation.apple-events",
    );
    expect(read("src-tauri/Info.plist")).toContain("NSAppleEventsUsageDescription");
  });

  it("keeps the signing identity out of the repository", () => {
    expect(tauri.bundle.macOS.signingIdentity).toBeUndefined();
  });

  it("targets ES2021+ in Vite so xterm.js DECRQM mode queries do not crash in strict production builds", async () => {
    const viteConfig = read("vite.config.ts");
    expect(viteConfig).toMatch(/target:\s*["']es202[1-9]["']/);

    const built = await viteBuild({
      root,
      logLevel: "silent",
      build: { write: false },
    });
    const outputs = Array.isArray(built) ? built : [built];
    const entryChunk = outputs
      .flatMap((o) => ("output" in o ? o.output : []))
      .find((item) => item.type === "chunk" && item.isEntry);
    expect(entryChunk && entryChunk.type === "chunk").toBe(true);
    if (entryChunk && entryChunk.type === "chunk") {
      const idx = entryChunk.code.indexOf("NOT_RECOGNIZED");
      expect(idx).toBeGreaterThan(-1);
      const snippet = entryChunk.code.slice(Math.max(0, idx - 120), idx + 240);
      expect(snippet).not.toContain("void 0||(");
    }
  });

  it("enables signed Tauri v2 updater artifacts pointing at GitHub Releases latest.json", () => {
    expect(tauri.bundle.createUpdaterArtifacts).toBe(true);
    expect(typeof tauri.plugins?.updater?.pubkey).toBe("string");
    expect(tauri.plugins.updater.pubkey.length).toBeGreaterThan(20);
    expect(tauri.plugins.updater.endpoints).toContain(
      "https://github.com/jarcos/kleiber/releases/latest/download/latest.json",
    );
  });
});

describe("release workflow", () => {
  const workflow = () => read(".github/workflows/release.yml");

  it("runs on version tags, gates first, and builds for Apple Silicon", () => {
    expect(workflow()).toContain('tags: ["v*"]');
    expect(workflow()).toContain("sh .gate");
    expect(workflow()).toContain("needs: gate");
    expect(workflow()).toContain("--target aarch64-apple-darwin");
  });

  it("reads every credential from GitHub Secrets", () => {
    for (const name of [
      "APPLE_CERTIFICATE",
      "APPLE_CERTIFICATE_PASSWORD",
      "APPLE_API_ISSUER",
      "APPLE_API_KEY",
      "APPLE_API_KEY_P8",
      "TAURI_SIGNING_PRIVATE_KEY",
    ]) {
      expect(workflow()).toContain(`secrets.${name} }}`);
    }
  });

  it("notarizes the DMG, generates latest.json, and publishes the release idempotently for tags only", () => {
    expect(workflow()).toContain("sh scripts/notarize-dmg.sh");
    expect(workflow()).toContain("sh scripts/generate-latest-json.sh");
    expect(workflow()).toContain("dist-release/latest.json");
    expect(workflow()).toContain("gh release create");
    expect(workflow()).toContain("gh release upload");
    expect(workflow()).toContain("--clobber");
    expect(workflow()).not.toContain("--draft");
    expect(workflow()).toContain("if: github.ref_type == 'tag'");
  });

  it("pins every third-party action to a commit", () => {
    const uses = [...workflow().matchAll(/uses:\s*(\S+)/g)].map((match) => match[1]);
    expect(uses.length).toBeGreaterThan(0);
    for (const action of uses) {
      expect(action).toMatch(/@[0-9a-f]{40}$/);
    }
  });

  it("configures a Vitest timeout generous enough for macOS CI coverage runs", () => {
    const vitestConfig = read("vitest.config.ts");
    const match = vitestConfig.match(/testTimeout:\s*(\d+)/);
    expect(match).not.toBeNull();
    expect(Number(match?.[1])).toBeGreaterThanOrEqual(15_000);
  });

  it("marks release helper scripts as executable", () => {
    for (const script of [
      "scripts/check-release-version.sh",
      "scripts/notarize-dmg.sh",
      "scripts/generate-latest-json.sh",
    ]) {
      const mode = statSync(join(root, script)).mode;
      expect(mode & 0o111).not.toBe(0);
    }
  });
});

describe("scripts/check-release-version.sh", () => {
  const check = (tag: string) =>
    spawnSync("sh", [join(root, "scripts/check-release-version.sh"), tag], { encoding: "utf8" });

  it("accepts a tag matching every manifest version", () => {
    expect(check(`v${version}`).status).toBe(0);
  });

  it("rejects mismatched or malformed tags", () => {
    expect(check("v99.0.0").status).not.toBe(0);
    expect(check(version).status).not.toBe(0);
    expect(check("").status).not.toBe(0);
  });
});

describe("scripts/notarize-dmg.sh", () => {
  let dir: string;

  const fake = (name: string, body: string) => {
    writeFileSync(join(dir, name), `#!/bin/sh\n${body}\n`);
    chmodSync(join(dir, name), 0o755);
  };

  const run = (status: string, env: Record<string, string> = {}) => {
    fake(
      "xcrun",
      `echo "xcrun $*" >> "${dir}/calls"
case "$1 $2" in
  "notarytool submit") echo '{"id":"abc-123","status":"${status}"}' ;;
esac`,
    );
    return spawnSync("sh", [join(root, "scripts/notarize-dmg.sh"), join(dir, "Kleiber.dmg")], {
      encoding: "utf8",
      env: {
        PATH: `${dir}:/usr/bin:/bin`,
        APPLE_API_KEY: "key-id",
        APPLE_API_ISSUER: "issuer",
        APPLE_API_KEY_PATH: join(dir, "key.p8"),
        ...env,
      },
    });
  };
  const calls = () => execFileSync("cat", [join(dir, "calls")], { encoding: "utf8" });

  beforeEach(() => {
    dir = mkdtempSync(join(tmpdir(), "kleiber-notary-"));
    writeFileSync(join(dir, "Kleiber.dmg"), "dmg");
    fake("spctl", `echo "spctl $*" >> "${dir}/calls"`);
    fake("hdiutil", `echo "hdiutil $*" >> "${dir}/calls"`);
  });
  afterEach(() => rmSync(dir, { recursive: true, force: true }));

  it("staples and assesses both the DMG and the app once accepted", () => {
    const result = run("Accepted");
    expect(result.status).toBe(0);
    expect(calls()).toContain("stapler staple");
    expect(calls()).toContain("stapler validate");
    expect(calls()).toContain("spctl --assess --type open");
    expect(calls()).toContain("spctl --assess --type execute");
    expect(calls()).toContain("hdiutil detach");
  });

  it("fails and prints the notary log when Apple rejects the build", () => {
    const result = run("Invalid");
    expect(result.status).not.toBe(0);
    expect(calls()).toContain("notarytool log abc-123");
    expect(calls()).not.toContain("stapler staple");
  });

  it("fails when Gatekeeper rejects the artifact", () => {
    fake("spctl", "exit 3");
    expect(run("Accepted").status).not.toBe(0);
  });

  it("refuses to run without notarization credentials", () => {
    expect(run("Accepted", { APPLE_API_KEY: "" }).status).not.toBe(0);
  });
});

describe("scripts/generate-latest-json.sh", () => {
  let dir: string;

  beforeEach(() => {
    dir = mkdtempSync(join(tmpdir(), "kleiber-updater-"));
    writeFileSync(join(dir, "Kleiber.app.tar.gz.sig"), "dW50cnVzdGVkLXNpZ25hdHVyZQ==\n");
  });
  afterEach(() => rmSync(dir, { recursive: true, force: true }));

  it("produces a valid Tauri v2 latest.json manifest for darwin-aarch64", () => {
    const outPath = join(dir, "latest.json");
    const result = spawnSync(
      "sh",
      [
        join(root, "scripts/generate-latest-json.sh"),
        "v0.1.1",
        join(dir, "Kleiber.app.tar.gz.sig"),
        "https://github.com/jarcos/kleiber/releases/download/v0.1.1/Kleiber_aarch64.app.tar.gz",
        outPath,
      ],
      { encoding: "utf8" },
    );

    expect(result.status).toBe(0);
    const parsed = JSON.parse(readFileSync(outPath, "utf8"));
    expect(parsed.version).toBe("0.1.1");
    expect(parsed.pub_date).toMatch(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$/);
    expect(parsed.platforms["darwin-aarch64"]).toEqual({
      signature: "dW50cnVzdGVkLXNpZ25hdHVyZQ==",
      url: "https://github.com/jarcos/kleiber/releases/download/v0.1.1/Kleiber_aarch64.app.tar.gz",
    });
  });

  it("rejects non-HTTPS URLs, invalid versions, or missing signature files", () => {
    const outPath = join(dir, "latest.json");
    const badUrl = spawnSync(
      "sh",
      [
        join(root, "scripts/generate-latest-json.sh"),
        "v0.1.1",
        join(dir, "Kleiber.app.tar.gz.sig"),
        "http://example.com/Kleiber.tar.gz",
        outPath,
      ],
      { encoding: "utf8" },
    );
    expect(badUrl.status).not.toBe(0);

    const badVersion = spawnSync(
      "sh",
      [
        join(root, "scripts/generate-latest-json.sh"),
        "main",
        join(dir, "Kleiber.app.tar.gz.sig"),
        "https://example.com/Kleiber.tar.gz",
        outPath,
      ],
      { encoding: "utf8" },
    );
    expect(badVersion.status).not.toBe(0);

    const missingSig = spawnSync(
      "sh",
      [
        join(root, "scripts/generate-latest-json.sh"),
        "0.1.1",
        join(dir, "missing.sig"),
        "https://example.com/Kleiber.tar.gz",
        outPath,
      ],
      { encoding: "utf8" },
    );
    expect(missingSig.status).not.toBe(0);
  });
});
