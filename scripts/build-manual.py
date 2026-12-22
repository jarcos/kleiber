#!/usr/bin/env python3
"""Regenerate the offline reader's content from both Markdown editions."""
import hashlib
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "docs"
READER = DOCS / "user-manual.html"
SOURCES = {"en": DOCS / "user-manual.md", "es": DOCS / "user-manual.es.md"}

QUICK_START_LABELS = {
    "en": ["Install Kleiber", "Set up your providers", "Connect a project",
           "Create a task", "Run and verify"],
    "es": ["Instala Kleiber", "Configura tus proveedores", "Conecta un proyecto",
           "Crea una tarea", "Ejecuta y verifica"],
}


def render_chapters(source):
    rendered = subprocess.check_output(
        ["pandoc", "-f", "gfm", "-t", "html5", "--syntax-highlighting=none",
         "--wrap=none"],
        input=source.read_text(encoding="utf-8"), text=True,
    )
    introduction = re.search(r"<p>.*?</p>", rendered)[0]
    parts = re.split(r'<h2 id="([^"]+)">(.*?)</h2>\n', rendered)
    chapters = list(zip(parts[1::3], parts[2::3], parts[3::3]))
    slug, title, body = chapters[0]
    chapters[0] = (slug, title, f'<div class="intro">{introduction}</div>\n{body}')
    return chapters


def add_checklist(body, lang):
    labels = QUICK_START_LABELS[lang]
    heading = "Guía paso a paso" if lang == "es" else "Step-by-step guide"
    tracker = (
        f'<div class="tracker"><strong>{heading}</strong><span></span>'
        f'<progress max="{len(labels)}" value="0"></progress></div>'
    )
    if '<ol type="1">' not in body:
        raise ValueError("The first chapter must contain an ordered setup checklist.")
    before, remaining = body.split('<ol type="1">', 1)
    items, after = remaining.split("</ol>", 1)
    if items.count("<li>") != len(labels):
        raise ValueError("Update the quick-start labels when changing the setup checklist.")
    for index, label in enumerate(labels):
        items = items.replace(
            "<li>", f'<li class="step"><label><input type="checkbox" '
            f'value="{index}"><span>{label}</span></label>', 1,
        )
    return f'{before}{tracker}<ol class="steps">{items}</ol>{after}'


def render_article(lang, chapters, english):
    if len(chapters) != len(english):
        raise ValueError("Both editions must contain the same chapters in the same order.")
    digest = hashlib.sha256(SOURCES[lang].read_bytes()).hexdigest()
    sections = [f'<article lang="{lang}" data-source-sha256="{digest}">']
    chapter_ids = {source[0]: target[0] for source, target in zip(chapters, english)}
    for (_, title, body), (slug, _, _) in zip(chapters, english):
        body = re.sub(r' id="[^"]+"', "", body)
        body = body.replace("<table>", '<div class="table" tabindex="0"><table>')
        body = body.replace("</table>", "</table></div>")
        body = re.sub(
            r"<p><strong>(Auto-fill|Use the actual|Comprueba el resultado)",
            r'<p class="notice"><strong>\1', body,
        )
        body = body.replace('<a href=".', '<a target="_blank" rel="noopener" href=".')
        body = body.replace('<a href="https', '<a target="_blank" rel="noopener" href="https')
        body = re.sub(
            r'href="#([^"]+)"',
            lambda match: f'href="#{chapter_ids.get(match[1], match[1])}"',
            body,
        )
        if slug == "first-task":
            body = add_checklist(body, lang)
        sections.append(f'<section data-slug="{slug}"><h2>{title}</h2>\n{body.strip()}\n</section>')
    sections.append("</article>")
    return "\n".join(sections)


def main():
    version = json.loads((ROOT / "package.json").read_text())["version"]
    html = READER.read_text(encoding="utf-8")
    english = render_chapters(SOURCES["en"])
    for lang, source in SOURCES.items():
        chapters = english if lang == "en" else render_chapters(source)
        article = render_article(lang, chapters, english)
        html, count = re.subn(
            rf'<article lang="{lang}"[^>]*>.*?</article>',
            lambda _: article, html, flags=re.DOTALL,
        )
        if count != 1:
            raise ValueError(f"Expected one {lang} article in the reader.")
    html, count = re.subn(
        r'(<div class="version">Kleiber &nbsp; / &nbsp; macOS &nbsp; · &nbsp; )v[^<]+',
        lambda match: match[1] + "v" + version, html,
    )
    if count != 1:
        raise ValueError("Expected one reader version label.")
    READER.write_text(html, encoding="utf-8")


if __name__ == "__main__":
    main()
