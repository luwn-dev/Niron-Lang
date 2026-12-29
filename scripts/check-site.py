"""Validate the Niron static site without network access."""
import html
import re
import json
import sys
import tomllib
import xml.etree.ElementTree as ET
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(sys.argv[1] if len(sys.argv) > 1 else "site").resolve()
BASE = "https://luwn-dev.github.io/Niron-Lang/"

class Page(HTMLParser):
    def __init__(self):
        super().__init__()
        self.ids = set()
        self.refs = []
        self.alts = {}
        self.canon = []
        self.lang = ""
        self.description = ""
        self.viewport = False
        self.h1 = 0
        self.in_json = False
        self.json = ""

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if "id" in a:
            assert a["id"] not in self.ids
            self.ids.add(a["id"])
        if tag == "html":
            self.lang = a.get("lang", "")
        if tag == "h1":
            self.h1 += 1
        if tag == "meta" and a.get("name") == "description":
            self.description = a.get("content", "")
        if tag == "meta" and a.get("name") == "viewport":
            self.viewport = "width=device-width" in a.get("content", "")
        if tag == "link" and a.get("rel") == "canonical":
            self.canon.append(a.get("href"))
        if tag == "link" and a.get("rel") == "alternate":
            self.alts[a.get("hreflang")] = a.get("href")
        if tag == "script" and a.get("type") == "application/ld+json":
            self.in_json = True
        self.refs.extend(a[k] for k in ("href", "src") if k in a)

    def handle_endtag(self, tag):
        if tag == "script":
            self.in_json = False

    def handle_data(self, data):
        if self.in_json:
            self.json += data

project = Path(__file__).resolve().parents[1]
version = tomllib.loads((project / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
pages = {}
for path in ROOT.rglob("*.html"):
    p = Page()
    p.feed(path.read_text(encoding="utf-8"))
    p.close()
    pages[path.resolve()] = p

for name, lang, url in (("index.html", "en", BASE), ("ru/index.html", "ru", BASE + "ru/")):
    p = pages[(ROOT / name).resolve()]
    page = (ROOT / name).read_text(encoding="utf-8")
    demo = page.split('class="hero-code"', 1)[1]
    source = (project / "examples/results.nrn").read_text(encoding="utf-8")
    expected = source.split("\n", 1)[1].strip()
    code = demo.split("<pre><code>", 1)[1].split("</code>", 1)[0]
    assert html.unescape(re.sub(r"<[^>]*>", "", code)) == expected, name
    assert "niron r results.nrn" in demo and "invalid index<br>missing<br>2" in demo, name
    for document in (f"releases/{version}.md", f"roadmap.{lang}.md"):
        assert (project / "docs" / document).is_file(), document
        assert f"https://github.com/luwn-dev/Niron-Lang/blob/main/docs/{document}" in p.refs, name
    assert p.lang == lang and p.canon == [url], name
    assert p.alts == {"en": BASE, "ru": BASE + "ru/", "x-default": BASE}, name
    assert p.description and p.viewport and p.h1 == 1, name
    metadata = json.loads(p.json)
    assert metadata["url"] == url and "version" not in metadata, name
    assert metadata["license"] == "https://github.com/luwn-dev/Niron-Lang/blob/main/LICENSING.md", name
    source = (ROOT / name).read_text(encoding="utf-8")
    assert "MIT OR Apache-2.0 OR GPL-3.0-only" in source, name
    assert "https://github.com/luwn-dev/Niron-Lang/blob/main/LICENSE" in p.refs, name
    assert "https://github.com/luwn-dev/Niron-Lang/releases/latest" in p.refs, name
    assert "https://github.com/luwn-dev/Niron-Lang/releases/latest/download/Niron-Windows-x64.zip" in p.refs, name
    assert {"main", "start", "language", "architecture", "roadmap", "licensing", "ecosystem"} <= p.ids

for path, p in pages.items():
    for ref in p.refs:
        u = urlsplit(ref)
        if u.scheme or u.netloc:
            continue
        rel = unquote(u.path)
        if not rel:
            target = path
        elif rel.startswith("/Niron-Lang/"):
            target = ROOT / rel.removeprefix("/Niron-Lang/")
        else:
            assert not rel.startswith("/"), ref
            target = path.parent / rel
        target = target.resolve()
        assert target.is_relative_to(ROOT), ref
        if target.is_dir():
            target /= "index.html"
        assert target.is_file(), f"{path}: {ref}"
        if u.fragment and target in pages:
            assert unquote(u.fragment) in pages[target].ids, ref

ns = {"s": "http://www.sitemaps.org/schemas/sitemap/0.9"}
assert {e.text for e in ET.parse(ROOT / "sitemap.xml").findall("s:url/s:loc", ns)} == {BASE, BASE + "ru/"}
assert (ROOT / ".nojekyll").is_file()
print("PASS: bilingual HTML, local assets, anchors, metadata and sitemap")
