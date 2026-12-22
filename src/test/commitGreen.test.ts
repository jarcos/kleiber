// @vitest-environment node
import { execFileSync, spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

describe("commit-green.sh", () => {
  let dir: string;
  let repo: string;
  const git = (...args: string[]) =>
    execFileSync("git", args, { cwd: repo, encoding: "utf8" }).trim();
  const commit = (workspace = repo) =>
    spawnSync("sh", ["scripts/commit-green.sh", "Test commit"], {
      cwd: workspace,
      encoding: "utf8",
    });

  beforeEach(() => {
    dir = mkdtempSync(join(tmpdir(), "kleiber-commit-"));
    repo = join(dir, "repo");
    mkdirSync(repo);
    git("init", "-b", "main");
    git("config", "core.hooksPath", "/dev/null");
    git("config", "user.name", "Kleiber Test");
    git("config", "user.email", "test@example.invalid");
    mkdirSync(join(repo, "scripts"));
    copyFileSync(resolve("scripts/commit-green.sh"), join(repo, "scripts/commit-green.sh"));
    writeFileSync(join(repo, ".gate"), "true\n");
    git("add", ".");
    git("commit", "-m", "Initial");
    git("init", "--bare", join(dir, "origin.git"));
    git("remote", "add", "origin", join(dir, "origin.git"));
    git("push", "origin", "main");
  });
  afterEach(() => rmSync(dir, { recursive: true, force: true }));

  it("commits in an isolated worktree without updating origin/main", () => {
    const initial = git("rev-parse", "main");
    const worktree = join(dir, "worktree");
    git("worktree", "add", "-b", "kleiber/t1", worktree);
    // A multi-command gate must run in full.
    writeFileSync(join(worktree, ".gate"), "true\ntest -f change.txt\n");
    writeFileSync(join(worktree, "change.txt"), "change");
    expect(commit(worktree).status).toBe(0);
    expect(git("log", "-1", "--format=%s", "kleiber/t1")).toBe("Test commit");
    expect(git("rev-parse", "main")).toBe(initial);
    expect(git("ls-remote", "origin", "refs/heads/main")).toContain(initial);
    expect(git("ls-remote", "origin", "refs/heads/kleiber/t1")).toBe("");
  });

  it("refuses arbitrary branches and a red gate on isolated branches", () => {
    const initial = git("rev-parse", "HEAD");
    git("switch", "-c", "feature/t1");
    writeFileSync(join(repo, "change.txt"), "change");
    expect(commit().status).not.toBe(0);
    expect(git("rev-parse", "HEAD")).toBe(initial);
    git("switch", "-c", "kleiber/t1");
    writeFileSync(join(repo, ".gate"), "true\nfalse\n");
    expect(commit().status).not.toBe(0);
    expect(git("rev-parse", "HEAD")).toBe(initial);
  });

  it("commits and pushes main, reporting push failures", () => {
    writeFileSync(join(repo, "change.txt"), "change");
    expect(commit().status).toBe(0);
    expect(git("ls-remote", "origin", "refs/heads/main")).toContain(git("rev-parse", "HEAD"));
    git("remote", "set-url", "origin", join(dir, "missing.git"));
    writeFileSync(join(repo, "change.txt"), "another change");
    expect(commit().status).not.toBe(0);
  });
});
