"""Assemble the Modalyx website in site/ for Vercel: the manual as a page, its screenshots,
the web version (trunk) in site/app and the Windows installer in site/download.

Run after `cargo build --release` and `cargo packager --release` (crates/mb-app), and after the
macOS and Linux installers of the same version are fetched (.github/workflows/installers.yml):
    python tools/build_site.py
then publish the folder:  vercel deploy site --prod

Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>
"""
import glob, hashlib, html, os, re, shutil, subprocess, tempfile


# The elements of theme.rs (crates/mb-app): oxide formulas, ions and FeOT are set as in the app.
ELEM = "|".join(sorted("H Li B C O F Na Mg Al Si P S Cl K Ca Sc Ti V Cr Mn Fe Co Ni Cu Zn Ga Rb Sr Y Zr Nb Mo Sn Cs Ba La Ce Pr Nd Sm Eu Gd Dy Er Yb Lu Hf Ta Pb Th".split(), key=len, reverse=True))


def sci(text):
    """SiO2 -> SiO<sub>2</sub>, Fe3+ -> Fe<sup>3+</sup>, FeOT -> FeO<sup>T</sup>, K_D -> K<sub>D</sub>."""
    text = re.sub(r"\bFeOT\b", "FeO<sup>T</sup>", text)
    text = re.sub(rf"\b({ELEM})(\d\+)", r"\1<sup>\2</sup>", text)
    text = re.sub(r"\bK_D\b", "K<sub>D</sub>", text)
    return re.sub(rf"\b(?:(?:{ELEM})\d*){{2,}}\b", lambda m: re.sub(r"(\d+)", r"<sub>\1</sub>", m[0]) if re.search(r"\d", m[0]) else m[0], text)


def esc(text):
    """Escaped text, with `code` kept as code and formulas set with sub- and superscripts."""
    out = re.sub(r"`([^`]+)`", r"<code>\1</code>", sci(html.escape(text)))
    # Links of the references; the full stop or comma after one stays outside it.
    return re.sub(r"https://doi\.org/[^\s<,]*[^\s<,.]", lambda m: f'<a href="{m[0]}">{m[0]}</a>', out)

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SITE = os.path.join(ROOT, "site")


def slug(text):
    return re.sub(r"\s+", "-", re.sub(r"[^\w\s-]", "", text.lower()).strip())


def manual_html(md):
    """The manual's own Markdown: headings, paragraphs, lists, quotes, tables and pictures."""
    out, toc, lines, i = [], [], md.splitlines(), 0
    while i < len(lines):
        line = lines[i]
        if not line.strip():
            i += 1
        elif m := re.match(r"(#{1,3}) (.*)", line):
            n, text = len(m[1]), m[2]
            out.append(f'<h{n} id="{slug(text)}">{html.escape(text)}</h{n}>')
            if n == 2:
                toc.append(f'<a href="#{slug(text)}">{html.escape(text)}</a>')
            i += 1
        elif m := re.match(r"!\[(.*)\]\((.*)\)", line):
            out.append(f'<figure><img src="{m[2]}" alt="{html.escape(m[1])}" loading="lazy"><figcaption>{html.escape(m[1])}</figcaption></figure>')
            i += 1
        else:
            # A block of lines of one kind: table, list, numbered list, quote or paragraph.
            kind = next(k for k, p in [("table", r"\|"), ("ul", r"[-*] "), ("ol", r"\d+\. "), ("quote", r"> "), ("p", "")] if re.match(p, line))
            block = []
            while i < len(lines) and lines[i].strip() and (kind == "p" and not re.match(r"#|!\[|\||[-*] |\d+\. |> ", lines[i]) or kind != "p" and re.match({"table": r"\|", "ul": r"[-*] ", "ol": r"\d+\. ", "quote": r"> "}[kind], lines[i])):
                block.append(lines[i])
                i += 1
            if kind == "table":
                rows = [[esc(c.strip().replace("\\|", "|")) for c in re.split(r"(?<!\\)\|", r.strip().strip("|"))] for r in block if not re.match(r"\|[\s:|-]+\|?$", r)]
                head = "".join(f"<th>{c}</th>" for c in rows[0])
                body = "".join("<tr>" + "".join(f"<td>{c}</td>" for c in r) + "</tr>" for r in rows[1:])
                out.append(f"<table><thead><tr>{head}</tr></thead><tbody>{body}</tbody></table>")
            elif kind in ("ul", "ol"):
                items = "".join("<li>" + esc(re.sub(r"^([-*]|\d+\.) ", "", b)) + "</li>" for b in block)
                out.append(f"<{kind}>{items}</{kind}>")
            elif kind == "quote":
                out.append("<blockquote>" + esc(" ".join(b[2:] for b in block)) + "</blockquote>")
            else:
                out.append("<p>" + esc(" ".join(block)) + "</p>")
    return f"""<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="author" content="Kishan Tiwari">
  <title>Modalyx user manual</title>
  <link rel="icon" href="logo.svg" type="image/svg+xml">
  <link rel="stylesheet" href="style.css">
</head>
<body>
<nav><div class="wrap">
  <a class="brand" href="./"><img src="logo.svg" alt="">Modalyx</a>
  <a href="./#download">Download</a>
  <a href="app/">Open in browser</a>
</div></nav>
<div class="wrap manual">
<aside>{''.join(toc)}</aside>
<article>
<p class="pdf-link"><a class="btn" href="modalyx-manual.pdf" download>Save the manual as PDF</a></p>
{chr(10).join(out)}
</article>
</div>
</body>
</html>
"""


def news_html(changelog, versions=2):
    """The newest versions of CHANGELOG.md as headings with their lists of changes."""
    parts = re.split(r"^## (\S+)\s*$", changelog, flags=re.M)[1:]
    out = []
    released = [(v, b) for v, b in zip(parts[::2], parts[1::2]) if v != "Unreleased"]
    for ver, body in released[:versions]:
        items = "".join(f"<li>{esc(l[2:])}</li>" for l in body.splitlines() if l.startswith("- "))
        out.append(f"<h3>Version {ver}</h3><ul>{items}</ul>")
    return "\n".join(out)


def fill(page, name, text):
    """Replace what stands between <!--name--> and <!--/name--> in the page."""
    new, n = re.subn(rf"(<!--{name}-->).*?(<!--/{name}-->)", lambda m: m[1] + text + m[2], page, flags=re.S)
    assert n, f"<!--{name}--> is missing from index.html"
    return new


CHROME = [r"C:\Program Files\Google\Chrome\Application\chrome.exe", "google-chrome", "chromium"]


def manual_pdf():
    """site/modalyx-manual.pdf: the manual page printed by headless Chrome with the print styles of
    style.css (Times New Roman, black, A4), then its document properties set: author kishan tiwari,
    no title, subject or keywords."""
    import fitz  # PyMuPDF
    chrome = next(c for c in CHROME if shutil.which(c) or os.path.exists(c))
    out = os.path.join(SITE, "modalyx-manual.pdf")
    with tempfile.TemporaryDirectory() as tmp:
        raw = os.path.join(tmp, "raw.pdf")
        url = "file:///" + os.path.join(SITE, "manual.html").replace(os.sep, "/")
        subprocess.run([chrome, "--headless=new", "--disable-gpu", "--no-pdf-header-footer",
                        f"--user-data-dir={tmp}", f"--print-to-pdf={raw}", url], check=True, capture_output=True)
        doc = fitz.open(raw)
        assert doc.page_count > 20, f"manual PDF has only {doc.page_count} pages"
        doc.set_metadata({"author": "kishan tiwari", "title": "", "subject": "", "keywords": "",
                          "creator": "", "producer": ""})
        doc.save(out, garbage=3, deflate=True)
        doc.close()


def main():
    md = open(os.path.join(ROOT, "docs", "manual.md"), encoding="utf-8").read()
    page = manual_html(md)
    # Every picture and every section of the manual reaches the page.
    assert page.count("<figure>") == md.count("\n!["), "pictures lost"
    assert page.count("<h2 ") == md.count("\n## "), "sections lost"
    assert 'id="4-quick-tour-with-the-demo-session"' in page
    open(os.path.join(SITE, "manual.html"), "w", encoding="utf-8").write(page)

    shutil.copytree(os.path.join(ROOT, "docs", "img"), os.path.join(SITE, "img"), dirs_exist_ok=True)
    shutil.copy(os.path.join(ROOT, "crates", "mb-app", "assets", "logo.svg"), SITE)
    manual_pdf()

    # The web version, with paths relative to site/app. TDM-GCC must not be on PATH for the wasm link.
    env = dict(os.environ, PATH=";".join(p for p in os.environ["PATH"].split(";") if p and "TDM-GCC" not in p))
    subprocess.run(["trunk", "build", "--release", "--public-url", "./", "--dist", os.path.join(SITE, "app")],
                   cwd=os.path.join(ROOT, "crates", "mb-app"), env=env, check=True, shell=os.name == "nt")
    # The loading percentage counts against the real size of the program.
    page = os.path.join(SITE, "app", "index.html")
    text = open(page, encoding="utf-8").read()
    wasm = os.path.join(SITE, "app", re.search(r"modalyx-[0-9a-f]+_bg\.wasm", text)[0])
    text, n = re.subn(r"const size = \d+", f"const size = {os.path.getsize(wasm)}", text)
    assert n == 1, "size of the program not in index.html"
    open(page, "w", encoding="utf-8", newline="\n").write(text)

    setup = max(glob.glob(os.path.join(ROOT, "target", "installer", "modalyx_*_x64-setup.exe")), key=os.path.getmtime)
    os.makedirs(os.path.join(SITE, "download"), exist_ok=True)
    shutil.copy(setup, os.path.join(SITE, "download", "modalyx-setup.exe"))
    # The desktop application reads this for "Check for updates".
    version = os.path.basename(setup).split("_")[1]
    open(os.path.join(SITE, "version.txt"), "w").write(version + "\n")
    # The front page names that version and lists what is new, from CHANGELOG.md.
    changelog = open(os.path.join(ROOT, "CHANGELOG.md"), encoding="utf-8").read()
    assert f"## {version}\n" in changelog, f"CHANGELOG.md has no section for {version}"
    index = os.path.join(SITE, "index.html")
    page = open(index, encoding="utf-8").read()
    page = fill(fill(page, "version", version), "news", "\n" + news_html(changelog) + "\n")
    # macOS and Linux: built by .github/workflows/installers.yml, fetched with
    # `gh run download <run id> -D target/installer` (one folder for each system).
    for name in ["modalyx-macos.dmg", "modalyx-linux.deb", "modalyx-linux.tar.gz"]:
        found = glob.glob(os.path.join(ROOT, "target", "installer", "**", name), recursive=True)
        assert found, f"{name} is missing: run the installers workflow and fetch its results"
        shutil.copy(max(found, key=os.path.getmtime), os.path.join(SITE, "download", name))
    # The SHA-256 of each download, listed under Get Modalyx.
    sums = "".join(f"{hashlib.sha256(open(os.path.join(SITE, 'download', n), 'rb').read()).hexdigest()}  {n}\n"
                   for n in ["modalyx-setup.exe", "modalyx-macos.dmg", "modalyx-linux.deb", "modalyx-linux.tar.gz"])
    page = fill(page, "sums", "\n" + sums)
    # The same list as a file: the Windows program checks a downloaded update against it before running it.
    open(os.path.join(SITE, "download", "SHA256SUMS"), "w", newline="\n").write(sums)
    open(index, "w", encoding="utf-8", newline="\n").write(page)
    print("site ready:", SITE, "| installer", os.path.basename(setup))


if __name__ == "__main__":
    main()
