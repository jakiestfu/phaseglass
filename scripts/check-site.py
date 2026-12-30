#!/usr/bin/env python3
"""Validate the published catalog as static HTML, without relying on JavaScript."""
import json
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import urljoin
from xml.etree import ElementTree

ROOT = Path(__file__).resolve().parents[1] / "target" / "pages"
BASE = "https://jakiestfu.github.io/phaseglass/"


class Page(HTMLParser):
    def __init__(self, url):
        super().__init__()
        self.url = url
        self.meta = {}
        self.links = set()
        self.text = {}
        self.field = None
        self.feed((ROOT / url.removeprefix(BASE) / "index.html").read_text())
        self.close()

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if tag == "meta":
            self.meta[a.get("property", a.get("name"))] = a.get("content")
        if tag == "link" and a.get("rel") == "canonical":
            self.meta["canonical"] = a["href"]
        if tag == "a" and "href" in a:
            self.links.add(urljoin(self.url, a["href"]))
        if tag == "img" and "src" in a:
            path = urljoin(self.url, a["src"])
            assert path.startswith(BASE) and (ROOT / path.removeprefix(BASE)).is_file(), path
        if tag in ("title", "h1") or (tag == "script" and a.get("type") == "application/ld+json"):
            assert tag not in self.text, (self.url, tag)
            self.field = tag
            self.text[tag] = ""

    def handle_data(self, data):
        if self.field:
            self.text[self.field] += data

    def handle_endtag(self, tag):
        if tag == self.field:
            self.field = None


def check():
    sitemap = ElementTree.parse(ROOT / "sitemap.xml")
    records = sitemap.findall("{*}url")
    urls = {r.findtext("{*}loc") for r in records}
    assert BASE in urls and len(records) == len(urls) > 1
    titles, summaries = set(), set()
    for record in records:
        url = record.findtext("{*}loc")
        assert url.startswith(BASE) and url.endswith("/"), url
        page = Page(url)
        assert page.meta["canonical"] == page.meta["og:url"] == url, url
        assert page.text["title"] and page.text["h1"], url
        assert page.text["title"] not in titles and page.meta["description"] not in summaries, url
        titles.add(page.text["title"])
        summaries.add(page.meta["description"])
        schema = json.loads(page.text["script"])
        assert schema["name"] == page.text["h1"] and schema["url"] == url, url
        guides = {link for link in page.links if link.startswith(BASE + "experiments/")}
        if url == BASE:
            assert guides == urls - {BASE}, guides ^ (urls - {BASE})
            assert schema["@type"] == "SoftwareApplication"
        else:
            assert schema["@type"] == "LearningResource", url
            assert schema["image"] == page.meta["og:image"] == record.findtext("{*}image/{*}loc"), url
            assert len(guides) == 3 and guides <= urls - {url}, url
            assert url.replace(BASE + "experiments/", "phaseglass://open/").rstrip("/") in page.links, url
    print(f"Verified {len(urls)} static pages, metadata, images, related guides and app links.")


if __name__ == "__main__":
    check()
