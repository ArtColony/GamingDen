#!/usr/bin/env python3
"""Build the GamingDen human-facing site. Python 3 standard library only.

Run through scripts/build-site.sh (which sets the working directory to the repository
root). What it does:

1. Pages. site/src/NAME.html (hand-written body) + site/src/_layout.html -> site/NAME.html.
2. Generated fragments, so the site cannot drift from the agent-facing documents:
     <!--gen:status:Heading-->        a table of docs/STATUS.md, by its heading
     <!--gen:journey-->               the flagship journey, statuses from docs/STATUS.md
     <!--gen:compat:Heading-->        a table of docs/audit/compatibility.md
     <!--gen:roadmap:Heading-->       a table of docs/roadmap/ROADMAP.md
     <!--gen:language-->              the measured language breakdown of the repository
     <!--gen:gallery:GROUP-->         figures from site/data/gallery.json
     <!--gen:lead-note-->             site/data/lead-note.html while STATUS.md has unverified rows
     <!--gen:built-->                 build date and pins
     <!--code:PATH-->  <!--code:PATH:FROM-TO-->   real source lines, escaped, never retyped
3. Assets. Copies the real renders from gallery/ into site/assets/gallery/.
4. Check. Every href, src and poster in every built page must resolve to a file in
   site/ (and a #fragment to an id in the target page). Any broken reference fails
   the build (exit status 1).
"""
import datetime
import html
import json
import os
import re
import shutil
import sys

ROOT = os.getcwd()
SITE = os.path.join(ROOT, "site")
SRC = os.path.join(SITE, "src")
errors = []
warnings = []


def read(path):
    with open(os.path.join(ROOT, path), encoding="utf-8") as f:
        return f.read()


# --------------------------------------------------------------------------- markdown
def md_inline(text):
    """The small subset the status documents use: code, bold, links."""
    out = html.escape(text, quote=False)
    out = re.sub(r"`([^`]+)`", lambda m: "<code>%s</code>" % m.group(1), out)
    out = re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", out)
    # Links point into docs/, which is not part of the site: keep the words, name the file.
    def link(m):
        label, target = m.group(1), m.group(2)
        if target.startswith("http"):
            return '<a href="%s">%s</a>' % (target, label)
        name = os.path.basename(target.split("#")[0]) or target
        return '%s <span class="docref">(%s)</span>' % (label, name) if name not in label else label
    out = re.sub(r"\[([^\]]+)\]\(([^)]+)\)", link, out)
    return out


def md_tables(path):
    """{heading: [header cells, [row cells...]]} for every table in a Markdown file."""
    tables = {}
    heading = ""
    rows = []
    def flush():
        nonlocal rows
        if rows:
            tables.setdefault(heading, []).append(rows)
        rows = []
    for line in read(path).splitlines():
        if line.startswith("#"):
            flush()
            heading = line.lstrip("#").strip()
        elif line.startswith("|"):
            cells = [c.strip() for c in re.split(r"(?<!\\)\|", line.strip().strip("|"))]
            cells = [c.replace("\\|", "|") for c in cells]
            if all(re.fullmatch(r":?-+:?", c) for c in cells):
                continue
            rows.append(cells)
        else:
            flush()
    flush()
    return tables


STATUS_CLASS = [
    ("not yet verified", "unverified"), ("not implemented", "planned"), ("blocked", "blocked"),
    ("partly", "partial"), ("verified", "verified"),
]


def status_badge(text):
    low = text.lower()
    for key, cls in STATUS_CLASS:
        if low.startswith(key):
            rest = text[len(key):].strip(" :;,.(")
            badge = '<span class="badge %s">%s</span>' % (cls, key)
            return badge + (" " + md_inline(text[len(key):].strip()) if rest else "")
    return md_inline(text)


def table_html(table, caption, source, status_col=None, classes=""):
    head, body = table[0], table[1:]
    out = ['<div class="table-wrap" tabindex="0" role="region" aria-label="%s">' % html.escape(caption),
           '<table class="%s"><caption>%s <span class="src">Generated from <code>%s</code></span></caption>'
           % (classes, html.escape(caption), source), "<thead><tr>"]
    out += ['<th scope="col">%s</th>' % md_inline(c) for c in head]
    out.append("</tr></thead><tbody>")
    for row in body:
        out.append("<tr>")
        for i, c in enumerate(row):
            cell = status_badge(c) if (status_col is not None and i == status_col) else md_inline(c)
            out.append("<td>%s</td>" % cell)
        out.append("</tr>")
    out.append("</tbody></table></div>")
    return "\n".join(out)


def find_table(path, heading):
    tables = md_tables(path)
    for h, ts in tables.items():
        if h.lower().startswith(heading.lower()):
            return ts[0]
    errors.append("%s: no table under a heading starting with %r" % (path, heading))
    return [["missing"], ["missing"]]


def gen_md_table(path, heading):
    table = find_table(path, heading)
    status_col = None
    for i, h in enumerate(table[0]):
        if h.lower() == "status":
            status_col = i
    return table_html(table, heading, path, status_col)


# ---------------------------------------------------------------------------- journey
def gen_journey():
    """The flagship journey: wording and status from docs/STATUS.md; what this site build
    itself observed (with a link to the evidence) from site/data/journey.json."""
    table = find_table("docs/STATUS.md", "Flagship journey")
    seen = json.loads(read("site/data/journey.json"))
    out = ['<ol class="journey">']
    for row in table[1:]:
        jid, step, status = row[0], row[1], row[2]
        evidence = row[3] if len(row) > 3 else ""
        note = seen.get(jid, {})
        out.append('<li class="step"><div class="step-id">%s</div><div class="step-body">' % jid)
        out.append('<h3>%s</h3>' % md_inline(step))
        out.append('<p class="step-status"><span class="label">docs/STATUS.md</span> %s%s</p>'
                   % (status_badge(status), (' <span class="ev">%s</span>' % md_inline(evidence)) if evidence else ""))
        if note:
            link = ""
            if note.get("href"):
                link = ' <a href="%s">%s</a>' % (note["href"], html.escape(note.get("link", "evidence")))
            out.append('<p class="step-seen"><span class="label">%s</span> %s%s</p>'
                       % (html.escape(note.get("kind", "seen in this build")), note["text"], link))
        out.append("</div></li>")
    out.append("</ol>")
    return "\n".join(out)


def gen_lead_note():
    tables = md_tables("docs/STATUS.md")
    unverified = sum(1 for ts in tables.values() for t in ts for r in t[1:]
                     if any(c.lower().startswith("not yet verified") for c in r))
    if unverified == 0:
        return ""
    note = read("site/data/lead-note.html")
    return note.replace("{{unverified}}", str(unverified))


def gen_tests():
    """site/data/test-run.txt is written by scripts/build-site.sh --tests: the summary
    lines of each suite as it printed them, with the date of the run."""
    try:
        text = read("site/data/test-run.txt").strip()
    except OSError:
        return ('<div class="note"><p>No test run has been recorded for this build. '
                'Run <code>scripts/build-site.sh --tests</code>.</p></div>')
    head, _, body = text.partition("\n")
    return ('<figure class="code"><figcaption><span class="kind actual">actual output</span> %s '
            '<span class="how"><span class="label">Produced by</span> <code>scripts/build-site.sh --tests</code></span></figcaption>'
            '<pre tabindex="0" class="tests"><code>%s</code></pre></figure>' % (html.escape(head), html.escape(body)))


# --------------------------------------------------------------------------- language
VENDORED = ("lib/", "cast/companion/", "cast/concierge/", "cast/machine/")
SKIP_DIRS = (".git/", ".tools/", "host/target/", "gallery/", ".claude/", "site/assets/")
LANG = {".ps": "PostScript", ".rs": "Rust", ".toml": "Configuration", ".sh": "Shell",
        ".py": "Python", ".html": "HTML/CSS/JS", ".css": "HTML/CSS/JS", ".js": "HTML/CSS/JS",
        ".yml": "Configuration"}
GENERATED_HTML = None  # filled in main(): built pages are not counted as source


def count_lines(path):
    n = 0
    try:
        with open(path, encoding="utf-8", errors="replace") as f:
            for line in f:
                if line.strip():
                    n += 1
    except OSError:
        pass
    return n


def area_of(rel):
    if rel.startswith("host/src/"):
        return "host"
    if rel.startswith("host/"):
        return "host-tests" if rel.startswith("host/tests/") else "host-config"
    if rel.startswith("site/") or rel.startswith("films/") or rel in (
            "scripts/build-site.sh", "scripts/films.sh", "scripts/preview-site.sh") or rel.startswith(".github/"):
        return "site-films"
    if rel.startswith("tests/") or "/tests/" in rel:
        return "tests"
    if rel.startswith("scripts/"):
        return "scripts"
    for p in ("games/", "personas/", "rooms/", "policies/", "cast/"):
        if rel.startswith(p):
            return "packages"
    if rel.startswith("sdk/") or rel in ("app.ps", "manifest.toml"):
        return "app-sdk"
    return "other"


def measure_language():
    files = []
    for base, dirs, names in os.walk(ROOT):
        relbase = os.path.relpath(base, ROOT).replace(os.sep, "/")
        relbase = "" if relbase == "." else relbase + "/"
        dirs[:] = [d for d in dirs if not any((relbase + d + "/").startswith(s) for s in SKIP_DIRS + VENDORED)]
        for n in names:
            rel = relbase + n
            ext = os.path.splitext(n)[1]
            if ext not in LANG or n == "Cargo.lock":
                continue
            if rel in GENERATED_HTML:
                continue
            files.append((rel, LANG[ext], area_of(rel), count_lines(os.path.join(base, n))))
    def total(pred):
        t = {}
        for rel, lang, area, n in files:
            if pred(rel, area):
                t[lang] = t.get(lang, 0) + n
        return t
    cuts = [
        ("Implementation", "app.ps, sdk/, the packages (games, personas, rooms, policies, GamingDen's own cast/), host/src, manifests; no tests",
         total(lambda r, a: a in ("app-sdk", "packages", "host", "host-config"))),
        ("Implementation and tests", "the above plus tests/, package tests, host/tests, the Python rules oracle and scripts/",
         total(lambda r, a: a in ("app-sdk", "packages", "host", "host-config", "tests", "host-tests", "scripts"))),
        ("Everything GamingDen wrote", "the above plus this site's sources, the film sources and their scripts",
         total(lambda r, a: True)),
    ]
    games = {}
    for rel, lang, area, n in files:
        m = re.match(r"games/([^/]+)/", rel)
        if m:
            g = games.setdefault(m.group(1), {})
            key = lang if "/tests/" not in rel else lang + " (tests)"
            g[key] = g.get(key, 0) + n
    vendored = 0
    for base, dirs, names in os.walk(ROOT):
        relbase = os.path.relpath(base, ROOT).replace(os.sep, "/") + "/"
        if any(relbase.startswith(v) for v in VENDORED):
            for n in names:
                if n.endswith(".ps"):
                    vendored += count_lines(os.path.join(base, n))
    return {"cuts": [{"name": c[0], "what": c[1], "lines": c[2]} for c in cuts],
            "games": games, "vendored_postscript_lines": vendored,
            "method": "non-blank lines of .ps .rs .toml .sh .py .yml .html .css .js; excluded: lib/, "
                      "cast/companion, cast/concierge, cast/machine (vendored), .tools/, host/target/, "
                      "gallery/, site/assets/, Cargo.lock, Markdown, JSON data and the built site pages"}


def group3(lines):
    ps = lines.get("PostScript", 0)
    rs = lines.get("Rust", 0)
    other = sum(v for k, v in lines.items() if k not in ("PostScript", "Rust"))
    return ps, rs, other


def gen_language(data):
    out = ['<div class="lang">']
    for cut in data["cuts"]:
        ps, rs, other = group3(cut["lines"])
        tot = max(ps + rs + other, 1)
        p = [100.0 * x / tot for x in (ps, rs, other)]
        detail = ", ".join("%s %d" % (k, v) for k, v in sorted(cut["lines"].items(), key=lambda kv: -kv[1]))
        out.append('<div class="lang-row"><h4>%s <span>%s</span></h4>' % (cut["name"], html.escape(cut["what"])))
        out.append('<div class="bar" role="img" aria-label="PostScript %.0f percent, Rust %.0f percent, other %.0f percent">'
                   '<span class="ps" style="width:%.2f%%"></span><span class="rs" style="width:%.2f%%"></span>'
                   '<span class="ot" style="width:%.2f%%"></span></div>' % (p[0], p[1], p[2], p[0], p[1], p[2]))
        out.append('<p class="lang-nums"><b class="k-ps">PostScript %.0f%%</b> (%d lines) · <b class="k-rs">Rust %.0f%%</b> (%d) · '
                   '<b class="k-ot">other %.0f%%</b> (%d) <span class="fine">%s</span></p></div>'
                   % (p[0], ps, p[1], rs, p[2], other, html.escape(detail)))
    out.append('<div class="lang-row target"><h4>INIT\'s directional target <span>for GamingDen-specific implementation; '
               '"not measured estimates or quotas"</span></h4>'
               '<div class="bar" role="img" aria-label="Target: PostScript 75 percent, Rust 20 percent, other 5 percent">'
               '<span class="ps" style="width:75%"></span><span class="rs" style="width:20%"></span><span class="ot" style="width:5%"></span></div>'
               '<p class="lang-nums"><b class="k-ps">PostScript about 75%</b> · <b class="k-rs">Rust about 20%</b> · <b class="k-ot">other about 5%</b></p></div>')
    rows = []
    for g, lines in sorted(data["games"].items()):
        impl = {k: v for k, v in lines.items() if "(tests)" not in k}
        tot = max(sum(impl.values()), 1)
        ps = impl.get("PostScript", 0)
        tests = sum(v for k, v in lines.items() if "(tests)" in k)
        rows.append("<tr><td><code>games/%s</code></td><td>%d</td><td>%d</td><td>%.0f%%</td><td>%d</td></tr>"
                    % (g, ps, tot - ps, 100.0 * ps / tot, tests))
    out.append('<div class="table-wrap" tabindex="0" role="region" aria-label="Game packages"><table><caption>Game packages '
               '<span class="src">INIT asks for 90 to 100%% PostScript in ordinary game packages</span></caption>'
               '<thead><tr><th scope="col">Package</th><th scope="col">PostScript lines</th><th scope="col">Other lines (manifest)</th>'
               '<th scope="col">PostScript share</th><th scope="col">Test lines (all languages)</th></tr></thead><tbody>%s</tbody></table></div>'
               % "".join(rows))
    out.append('<p class="fine">Method: %s. Vendored upstream PostScript not counted above: %d lines. '
               'Measured at build time by <code>site/tools/build.py</code>; data in <code>site/data/language.json</code>.</p></div>'
               % (html.escape(data["method"]), data["vendored_postscript_lines"]))
    return "\n".join(out)


# ---------------------------------------------------------------------------- gallery
def gen_gallery(group, items):
    out = ['<div class="gallery">']
    n = 0
    for it in items:
        if it["group"] != group:
            continue
        n += 1
        kind = it.get("kind", "actual render")
        cls = "actual" if kind.startswith("actual") else "concept"
        out.append('<figure class="shot %s" id="%s">' % (cls, it["id"]))
        if it["file"].endswith(".mp4"):
            out.append('<video controls preload="none" playsinline poster="%s" aria-label="%s"><source src="%s" type="video/mp4"></video>'
                       % (it["poster"], html.escape(it["alt"]), it["file"]))
        else:
            out.append('<a href="%s"><img loading="lazy" src="%s" alt="%s" width="%d" height="%d"></a>'
                       % (it["file"], it["file"], html.escape(it["alt"]), it.get("w", 1280), it.get("h", 800)))
        out.append('<figcaption><span class="kind %s">%s</span> %s' % (cls, kind, it["caption"]))
        if it.get("how"):
            out.append('<span class="how"><span class="label">Produced by</span> <code>%s</code></span>' % html.escape(it["how"]))
        out.append("</figcaption></figure>")
    out.append("</div>")
    if n == 0:
        if group == "unlisted":
            return ""
        errors.append("gallery group %r has no items" % group)
    if group == "unlisted":
        out.insert(0, '<h3>Not yet described</h3><p class="fine">Renders found in <code>gallery/</code> that have no caption in <code>site/data/gallery.json</code> yet.</p>')
    return "\n".join(out)


def png_size(path):
    with open(path, "rb") as f:
        head = f.read(24)
    if head[:8] != b"\x89PNG\r\n\x1a\n":
        return (1280, 800)
    return (int.from_bytes(head[16:20], "big"), int.from_bytes(head[20:24], "big"))


def load_gallery():
    """site/data/gallery.json lists every render with its caption. A PNG that exists in
    gallery/ but is not listed is still shown, in a group of its own, with a caption that
    says nobody has described it yet: a render is never silently dropped."""
    items = json.loads(read("site/data/gallery.json"))
    listed = set()
    dest = os.path.join(SITE, "assets", "gallery")
    shutil.rmtree(dest, ignore_errors=True)
    os.makedirs(dest, exist_ok=True)
    for it in items:
        src = it.get("source")
        if src:
            listed.add(src)
            full = os.path.join(ROOT, src)
            if not os.path.exists(full):
                errors.append("gallery.json: %s does not exist" % src)
                continue
            if it.get("file", "").startswith("assets/gallery/"):
                name = it["file"][len("assets/gallery/"):]
            else:
                name = src[len("gallery/"):].replace("/", "-")
                it["file"] = "assets/gallery/" + name
            shutil.copyfile(full, os.path.join(dest, name))
        f = os.path.join(SITE, it["file"])
        if it["file"].endswith(".png") and os.path.exists(f):
            it["w"], it["h"] = png_size(f)
    extra = []
    for base, dirs, names in os.walk(os.path.join(ROOT, "gallery")):
        for n in sorted(names):
            rel = os.path.relpath(os.path.join(base, n), ROOT).replace(os.sep, "/")
            if not n.endswith(".png") or rel in listed or rel.startswith("gallery/site/") or rel.startswith("gallery/films/"):
                continue
            name = rel[len("gallery/"):].replace("/", "-")
            shutil.copyfile(os.path.join(base, n), os.path.join(dest, name))
            w, h = png_size(os.path.join(dest, name))
            extra.append({"id": "x-" + name[:-4], "group": "unlisted", "file": "assets/gallery/" + name, "w": w, "h": h,
                          "kind": "actual render",
                          "alt": "A render found in the gallery directory, not yet described: " + n,
                          "caption": "<code>%s</code>. Found in <code>gallery/</code> when the site was built; written by "
                                     "another workstream's script and not yet captioned here." % rel, "how": ""})
            warnings.append("gallery: %s is not in site/data/gallery.json (shown as unlisted)" % rel)
    return items + extra


# ------------------------------------------------------------------------------- code
def highlight(text, lang):
    esc = html.escape(text, quote=False)
    if lang == "ps":
        def paint(line):
            m = re.search(r"(?<![\\(\w])%.*$", line)
            body, com = (line[:m.start()], line[m.start():]) if m else (line, "")
            body = re.sub(r"(?<![\w&])(/[A-Za-z][\w.?!-]*)", r'<span class="n">\1</span>', body)
            return body + ('<span class="c">%s</span>' % com if com else "")
        esc = "\n".join(paint(l) for l in esc.split("\n"))
    elif lang in ("toml", "sh"):
        esc = re.sub(r"(?m)^(\s*#.*)$", r'<span class="c">\1</span>', esc)
        if lang == "toml":
            esc = re.sub(r"(?m)^(\[[^\]]+\])$", r'<span class="n">\1</span>', esc)
    return esc


def gen_code(spec):
    """PATH | PATH:FROM-TO | PATH@REGEX+N  (N lines starting at the first line matching REGEX)."""
    label = None
    if "@" in spec:
        path, rest = spec.split("@", 1)
        pattern, _, count = rest.rpartition("+")
        try:
            lines = read(path).splitlines()
        except OSError:
            errors.append("code include: %s not found" % path)
            return ""
        start = next((i for i, l in enumerate(lines) if re.search(pattern, l)), None)
        if start is None:
            errors.append("code include: no line of %s matches %r" % (path, pattern))
            return ""
        lines = lines[start:start + int(count)]
        label = "%s, from line %d" % (path, start + 1)
    else:
        parts = spec.split(":")
        path = parts[0]
        try:
            lines = read(path).splitlines()
        except OSError:
            errors.append("code include: %s not found" % path)
            return ""
        label = path
        if len(parts) > 1:
            a, b = [int(x) for x in parts[1].split("-")]
            if b > len(lines):
                errors.append("code include: %s has only %d lines, wanted %d-%d" % (path, len(lines), a, b))
            lines = lines[a - 1:b]
            label = "%s, lines %d to %d" % (path, a, b)
    ext = os.path.splitext(path)[1].lstrip(".")
    lang = {"ps": "ps", "toml": "toml", "sh": "sh"}.get(ext, "")
    return ('<figure class="code"><figcaption><span class="kind actual">real source</span> <code>%s</code></figcaption>'
            '<pre tabindex="0"><code>%s</code></pre></figure>' % (label, highlight("\n".join(lines), lang)))


def highlight_inline_blocks(page):
    def repl(m):
        return '<pre tabindex="0" class="%s"><code>%s</code></pre>' % (m.group(1), highlight(html.unescape(m.group(2)), m.group(1)))
    return re.sub(r'<pre class="(ps|toml|sh)"><code>(.*?)</code></pre>', repl, page, flags=re.S)


# ------------------------------------------------------------------------------ pages
NAV = [("index", "Overview"), ("play", "Play"), ("characters", "Characters"), ("architecture", "Architecture"),
       ("packages", "Packages"), ("engineering", "Engineering"), ("multiplayer-and-agora", "Multiplayer &amp; Agora"),
       ("status", "Status"), ("gallery", "Gallery")]


def build_pages(language, gallery):
    layout = read("site/src/_layout.html")
    release = dict((r[0], r[1]) for r in find_table("docs/STATUS.md", "Release state")[1:])
    built = ('Built %s from the working tree. Engine %s; films %s.'
             % (datetime.date.today().isoformat(), md_inline(release.get("Engine", "?")), "<code>psanim</code> 0.3.0 (released)"))
    pages = {}
    for name, _ in NAV:
        src = read("site/src/%s.html" % name)
        meta = dict(re.findall(r"^<!--\s*(title|description|lede):\s*(.*?)\s*-->$", src, flags=re.M))
        body = re.sub(r"^<!--\s*(title|description|lede):.*?-->\n", "", src, flags=re.M)

        def gen(m):
            kind, _, arg = m.group(1).partition(":")
            if kind == "status":
                return gen_md_table("docs/STATUS.md", arg)
            if kind == "compat":
                return gen_md_table("docs/audit/compatibility.md", arg)
            if kind == "roadmap":
                return gen_md_table("docs/roadmap/ROADMAP.md", arg)
            if kind == "journey":
                return gen_journey()
            if kind == "language":
                return gen_language(language)
            if kind == "gallery":
                return gen_gallery(arg, gallery)
            if kind == "lead-note":
                return gen_lead_note()
            if kind == "built":
                return built
            if kind == "tests":
                return gen_tests()
            errors.append("%s: unknown generator %s" % (name, m.group(1)))
            return ""
        body = re.sub(r"<!--gen:(.*?)-->", gen, body)
        body = re.sub(r"<!--code:(.*?)-->", lambda m: gen_code(m.group(1)), body)
        body = highlight_inline_blocks(body)
        nav = "\n".join('<li><a href="%s.html"%s>%s</a></li>' % (n, ' aria-current="page"' if n == name else "", label)
                        for n, label in NAV)
        page = (layout.replace("{{title}}", meta.get("title", "GamingDen"))
                .replace("{{description}}", html.escape(meta.get("description", ""), quote=True))
                .replace("{{nav}}", nav).replace("{{body}}", body).replace("{{built}}", built)
                .replace("{{page}}", name))
        pages[name] = page
        with open(os.path.join(SITE, name + ".html"), "w", encoding="utf-8") as f:
            f.write(page)
    return pages


# -------------------------------------------------------------------------- link check
def check_links(pages):
    ids = {name: set(re.findall(r'\sid="([^"]+)"', page)) for name, page in pages.items()}
    count = 0
    for name, page in pages.items():
        refs = re.findall(r'\s(?:href|src|poster)="([^"]+)"', page)
        for ref in refs:
            count += 1
            if ref.startswith(("http://", "https://", "mailto:", "data:")):
                continue
            path, _, frag = ref.partition("#")
            target = name + ".html" if path == "" else path
            full = os.path.normpath(os.path.join(SITE, target))
            if not full.startswith(SITE) or not os.path.isfile(full):
                errors.append("%s.html: broken reference %s" % (name, ref))
                continue
            if frag and target.endswith(".html"):
                tname = os.path.basename(target)[:-5]
                if tname in ids and frag not in ids[tname]:
                    errors.append("%s.html: no id #%s in %s" % (name, frag, target))
        for img in re.findall(r"<img\b[^>]*>", page):
            if not re.search(r'\salt="', img):
                errors.append("%s.html: an <img> has no alt text: %s" % (name, img[:80]))
    return count


def main():
    global GENERATED_HTML
    GENERATED_HTML = set("site/%s.html" % n for n, _ in NAV)
    language = measure_language()
    os.makedirs(os.path.join(SITE, "data"), exist_ok=True)
    with open(os.path.join(SITE, "data", "language.json"), "w", encoding="utf-8") as f:
        json.dump(language, f, indent=1, sort_keys=True)
        f.write("\n")
    gallery = load_gallery()
    pages = build_pages(language, gallery)
    refs = check_links(pages)
    for w in warnings:
        print("warning: " + w)
    if errors:
        for e in errors:
            print("ERROR: " + e)
        print("site build FAILED: %d problem(s)" % len(errors))
        return 1
    print("site: %d pages built, %d references checked, all resolve" % (len(pages), refs))
    for cut in language["cuts"]:
        ps, rs, other = group3(cut["lines"])
        tot = max(ps + rs + other, 1)
        print("language  %-28s PostScript %5.1f%%  Rust %5.1f%%  other %5.1f%%  (%d lines)"
              % (cut["name"], 100.0 * ps / tot, 100.0 * rs / tot, 100.0 * other / tot, tot))
    return 0


if __name__ == "__main__":
    sys.exit(main())
