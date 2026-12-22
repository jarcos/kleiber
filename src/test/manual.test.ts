import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { join } from "node:path";
import { expect, it } from "vitest";

const manual = (extension: string) =>
  readFileSync(join(__dirname, "../../docs/user-manual." + extension), "utf8");

it("keeps the generated bilingual reader synchronized with both source manuals and the app version", () => {
  const doc = new DOMParser().parseFromString(manual("html"), "text/html");
  const { version } = JSON.parse(readFileSync(join(__dirname, "../../package.json"), "utf8"));
  expect(doc.querySelector(".version")?.textContent).toContain(`v${version}`);
  for (const [lang, extension] of [["en", "md"], ["es", "es.md"]] as const) {
    const source = manual(extension);
    const digest = createHash("sha256").update(source).digest("hex");
    const article = doc.querySelector(`article[lang="${lang}"]`);
    expect(article?.getAttribute("data-source-sha256")).toEqual(digest);
    expect(source).toContain(`**${lang === "es" ? "versión " : ""}${version}`);
    const headings = [...source.replace(/```[^]*?```/g, "").matchAll(/^## (.+)$/gm)]
      .map((match) => match[1]);
    expect(Array.from(article!.querySelectorAll("section h2"), (heading) => heading.textContent))
      .toEqual(headings);
  }
});

it("provides every manual chapter and runnable example in both offline editions", () => {
  const markdown = manual("md");
  const headings = [...markdown.replace(/```[^]*?```/g, "").matchAll(/^## (.+)$/gm)]
    .map((match) => match[1]);
  const doc = new DOMParser().parseFromString(manual("html"), "text/html");
  expect(doc.querySelector("script[src], link[rel=stylesheet], img[src^=http]")).toBeNull();
  const chapters = (lang: string) =>
    Array.from(doc.querySelectorAll(`article[lang="${lang}"] section`));
  const english = chapters("en");
  expect(english.map((section) => section.querySelector("h2")?.textContent)).toEqual(headings);
  const spanish = chapters("es");
  expect(spanish).toHaveLength(english.length);
  english.forEach((section, index) => {
    const translation = spanish[index]!;
    expect(translation.getAttribute("data-slug")).toEqual(section.getAttribute("data-slug"));
    for (const selector of ["h3", "table", "li", "pre"]) {
      expect(translation.querySelectorAll(selector)).toHaveLength(section.querySelectorAll(selector).length);
    }
  });
  const examples = [...markdown.matchAll(/```\w+\n([\s\S]*?)```/g)].map((match) => match[1]!.trim());
  for (const lang of ["en", "es"]) {
    const blocks = doc.querySelectorAll(`article[lang="${lang}"] pre code`);
    expect(Array.from(blocks, (block) => block.textContent?.trim())).toEqual(examples);
  }
});
