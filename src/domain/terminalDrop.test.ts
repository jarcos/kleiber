import { describe, expect, it } from "vitest";
import { escapeShellPath, formatDroppedPaths } from "./terminalDrop";

describe("escapeShellPath", () => {
  it("leaves plain paths untouched", () => {
    expect(escapeShellPath("/tmp/shots/a-b_c.1,2:@%+=.png")).toBe(
      "/tmp/shots/a-b_c.1,2:@%+=.png",
    );
  });

  it("backslash-escapes spaces, quotes, and shell metacharacters", () => {
    expect(escapeShellPath("/tmp/My Shot (1).png")).toBe(
      "/tmp/My\\ Shot\\ \\(1\\).png",
    );
    expect(escapeShellPath(`/tmp/it's "q".txt`)).toBe(
      `/tmp/it\\'s\\ \\"q\\".txt`,
    );
    expect(escapeShellPath("/tmp/$a;b&c|d*e?f`g\\h!i#j~k<l>m[n]{o}^.md")).toBe(
      "/tmp/\\$a\\;b\\&c\\|d\\*e\\?f\\`g\\\\h\\!i\\#j\\~k\\<l\\>m\\[n\\]\\{o\\}\\^.md",
    );
  });

  it("keeps non-ASCII characters readable", () => {
    expect(escapeShellPath("/tmp/diseño 🎼 PM.png")).toBe(
      "/tmp/diseño\\ 🎼 PM.png",
    );
  });

  it("uses ANSI-C quoting so control characters never reach the prompt raw", () => {
    expect(escapeShellPath("/tmp/a\nb\rc\td\u001be'f\\g")).toBe(
      "$'/tmp/a\\nb\\rc\\td\\x1be\\'f\\\\g'",
    );
  });
});

describe("formatDroppedPaths", () => {
  it("returns a single escaped path followed by a separator space", () => {
    expect(formatDroppedPaths(["/tmp/one file.png"])).toBe(
      "/tmp/one\\ file.png ",
    );
  });

  it("joins several paths with spaces in drop order", () => {
    expect(formatDroppedPaths(["/tmp/a.png", "/tmp/b c.pdf"])).toBe(
      "/tmp/a.png /tmp/b\\ c.pdf ",
    );
  });

  it("returns nothing for drops without file paths", () => {
    expect(formatDroppedPaths([])).toBe("");
    expect(formatDroppedPaths([""])).toBe("");
  });
});
