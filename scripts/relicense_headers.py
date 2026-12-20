#!/usr/bin/env python3

from __future__ import annotations

import argparse
import re
import subprocess
import sys
import tempfile
from pathlib import Path

CLI_DESCRIPTION = """Apply the house MPL-2.0 header (shape C) to owned source files.

Carries the 2026-08-22 license ruling into a repository's sources. See
design_docs/2026-08-22_license_posture_brief.md for the ruling and
design_docs/archive_docs/2026-10-28/2026-08-22_license_sweep_plan.md
for the process; invariants 1-3 are implemented here.

Provenance before license: a file receives Exhibit A only if Mark wrote it.
Paths listed in the repository's LICENSES.md are skipped entirely.

Modes:
  --dry-run   list files that would change, and why
  --apply     write the changes
  --audit     counts per repository (manifests by license, unheaded owned
              sources, Exhibit B hits, LICENSE files present)
  --check     the gate: exit 1 if an owned source lacks Exhibit A or carries
              Exhibit B (index-based, about a second; stack seams plan S80)
  --self-test planted defects must fail --check and a clean fixture pass it

Line endings are preserved per file. Rerunning --apply is a no-op.
"""

NOTICE = "Mark Alan Boykin"
YEAR = "2026"

EXHIBIT_A = [
    "This Source Code Form is subject to the terms of the Mozilla Public",
    "License, v. 2.0. If a copy of the MPL was not distributed with this",
    "file, You can obtain one at https://mozilla.org/MPL/2.0/.",
]
SPDX = "SPDX-License-Identifier: MPL-2.0"
COVERED_MARK = "This Source Code Form"
EXHIBIT_B = "Incompatible With " + "Secondary Licenses"

COMMENT = {
    ".rs": "//",
    ".js": "//",
    ".mjs": "//",
    ".wgsl": "//",
    ".py": "#",
    ".ps1": "#",
}

HEADER_PAT = re.compile(
    r"^\s*(?://|#)\s*("
    r"Copyright\b"
    r"|This Source Code Form"
    r"|License, v\. 2\.0"
    r"|file, You can obtain one"
    r"|SPDX-License-Identifier"
    r"|Licensed under"
    r"|Permission is hereby granted"
    r")",
    re.IGNORECASE,
)


def git_tracked(repo, exts):
    out = subprocess.run(
        ["git", "-C", str(repo), "ls-files", "-z"],
        capture_output=True, text=True, check=True,
    ).stdout
    files = []
    for rel in out.split("\0"):
        if not rel:
            continue
        p = Path(rel)
        if p.suffix in exts:
            files.append(p)
    return files


SKIP_SECTIONS = {"retained licenses", "frozen evidence"}


def load_ledger(repo):
    led = repo / "LICENSES.md"
    if not led.exists():
        return []
    skips = []
    in_section = False
    text = led.read_text(encoding="utf-8", errors="replace")
    for line in text.splitlines():
        s = line.strip()
        if s.startswith("#"):
            in_section = s.lstrip("#").strip().lower() in SKIP_SECTIONS
            continue
        if not in_section or not s.startswith("|"):
            continue
        cells = [c.strip() for c in s.strip("|").split("|")]
        if not cells:
            continue
        m = re.fullmatch(r"`([^`]+)`", cells[0])
        if m:
            skips.append(m.group(1).strip().rstrip("/"))
    return sorted(set(skips))


def skipped(rel, skips):
    s = rel.as_posix()
    for sk in skips:
        if s == sk or s.startswith(sk + "/"):
            return sk
    return None


def detect_eol(raw):
    i = raw.find(b"\n")
    if i > 0 and raw[i - 1:i] == b"\r":
        return "\r\n"
    return "\n"


def build_header(tok, bare):
    lines = []
    if not bare:
        lines.append(tok + " Copyright " + YEAR + " " + NOTICE)
    for l in EXHIBIT_A:
        lines.append(tok + " " + l)
    lines.append(tok + " " + SPDX)
    return lines


OWN_NOTICE = re.compile(r"Copyright\b.*\bMark\b", re.IGNORECASE)


def restrip(body):
    lead = []
    i = 0
    if body and body[0].startswith("#!") and not body[0].startswith("#!["):
        lead.append(body[0])
        i = 1
    while i < len(body) and not body[i].strip():
        i += 1
    start = i
    while i < len(body) and HEADER_PAT.match(body[i]):
        i += 1
    if i == start:
        return lead, [], body[len(lead):]
    stripped = body[start:i]
    if i < len(body) and not body[i].strip():
        i += 1
    return lead, stripped, body[i:]


HEAD_SPAN = 12


def already_covered(body):
    return any(COVERED_MARK in l for l in body[:HEAD_SPAN])


def strip_block_header(body):
    i = 0
    while i < len(body) and not body[i].strip():
        i += 1
    if i >= len(body) or not body[i].lstrip().startswith("/*"):
        return [], body
    j = i
    while j < len(body) and "*/" not in body[j]:
        j += 1
    if j >= len(body):
        return [], body
    block = body[i:j + 1]
    if not any(COVERED_MARK in l for l in block):
        return [], body
    rest = body[j + 1:]
    if rest and not rest[0].strip():
        rest = rest[1:]
    return block, rest


def process(path, tok, bare, retain=False, renormalize=False):
    raw = path.read_bytes()
    eol = detect_eol(raw)
    enc = "utf-8-sig" if raw[:3] == b"\xef\xbb\xbf" else "utf-8"
    text = raw.decode(enc)
    body = text.split("\n")
    body = [l[:-1] if l.endswith("\r") else l for l in body]

    if already_covered(body):
        if not renormalize:
            return False, "already Exhibit A", text
        block, rest = strip_block_header(body)
        if block:
            foreign = [l for l in block if "Copyright" in l and not OWN_NOTICE.search(l)]
            header = build_header(tok, bare)
            new = foreign + header + [""] + rest
            out = eol.join(new)
            return out.encode("utf-8") != raw, "renormalize block header", out

    had = any(HEADER_PAT.match(l) for l in body[:8])
    lead, stripped, rest = restrip(body)

    foreign = []
    if retain:
        foreign = [l for l in stripped
                   if "Copyright" in l and not OWN_NOTICE.search(l)]

    header = build_header(tok, bare)
    new = lead + ([""] if lead else []) + foreign + header + [""] + rest
    out = eol.join(new)
    changed = out.encode("utf-8") != raw
    why = "replace existing header" if had else "add header"
    if foreign:
        why += " (+%d retained)" % len(foreign)
    return changed, why, out


def external_notices(repo):
    path = repo / "SOURCE-NOTICES.md"
    covered = set()
    incompatible = set()
    if path.is_file():
        for item in path.read_text(encoding="utf-8").split("\n## Notice ")[1:]:
            _, start, tail = item.partition("```text\n")
            text, end, paths = tail.partition("\n```\n")
            if not start or not end:
                raise ValueError(f"Malformed source notice: {path}")
            names = set(re.findall(r"^- `([^`\n]+)`$", paths, re.MULTILINE))
            if COVERED_MARK in text:
                covered.update(names)
            if EXHIBIT_B in text:
                incompatible.update(names)
    return covered, incompatible


def cmd_audit(repo):
    manifests = subprocess.run(
        ["git", "-C", str(repo), "ls-files", "*Cargo.toml"],
        capture_output=True, text=True).stdout.split()
    counts = {}
    for m in manifests:
        try:
            t = (repo / m).read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        mm = re.search(r'^license\s*=\s*"([^"]+)"', t, re.M)
        if mm:
            key = mm.group(1)
        elif "license.workspace" in t:
            key = "workspace"
        else:
            key = "(none)"
        counts[key] = counts.get(key, 0) + 1

    skips = load_ledger(repo)
    srcs = git_tracked(repo, list(COMMENT))
    owned = [p for p in srcs if not skipped(p, skips)]
    covered, incompatible = external_notices(repo)
    unheaded = 0
    exhibit_b = 0
    for p in owned:
        try:
            t = (repo / p).read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        if COVERED_MARK not in t and p.as_posix() not in covered:
            unheaded += 1
        if EXHIBIT_B in t or p.as_posix() in incompatible:
            exhibit_b += 1

    lic = sorted(x.name for x in repo.glob("LICENSE*"))
    print("repo                 " + repo.name)
    print("manifests            " + str(dict(sorted(counts.items()))))
    print("owned sources        %d (of %d tracked)" % (len(owned), len(srcs)))
    print("  without Exhibit A  %d   (must be 0)" % unheaded)
    print("  Exhibit B hits     %d   (must be 0)" % exhibit_b)
    print("LICENSE files        " + (str(lic) if lic else "(none)"))
    print("ledger paths         %d  %s" % (len(skips), skips))


def header_violations(repo):
    skips = load_ledger(repo)
    specs = ["*" + ext for ext in COMMENT]

    def grep(mode, needle):
        r = subprocess.run(
            ["git", "-C", str(repo), "grep", mode, "-z", "-F", "-e", needle, "--"] + specs,
            capture_output=True, text=True, encoding="utf-8")
        if r.returncode not in (0, 1):
            raise RuntimeError("git grep failed in %s: %s" % (repo, r.stderr.strip()))
        return sorted(p for p in r.stdout.split("\0")
                      if p and Path(p).suffix in COMMENT and not skipped(Path(p), skips))

    covered, incompatible = external_notices(repo)
    return sorted(set(grep("-L", COVERED_MARK)) - covered), sorted(set(grep("-l", EXHIBIT_B)) | incompatible)


def cmd_check(repo):
    unheaded, exhibit_b = header_violations(repo)
    for p in unheaded:
        print("  without Exhibit A  " + p)
    for p in exhibit_b:
        print("  Exhibit B notice   " + p)
    if unheaded or exhibit_b:
        print("header check FAILED: %d without Exhibit A, %d with Exhibit B. "
              "Run --apply on a clean tree, or ledger third-party and frozen "
              "paths in LICENSES.md." % (len(unheaded), len(exhibit_b)))
        return 1
    print("header check passed: every owned source carries Exhibit A, none Exhibit B")
    return 0


def self_test():
    rs_header = "\n".join(build_header("//", False))
    fixture = {
        "src/headed.rs": rs_header + "\n\nfn a() {}\n",
        "src/bare.rs": "fn b() {}\n",
        "src/short.rs": "// Copyright 2026 Mark Alan Boykin\n// " + SPDX + "\nfn c() {}\n",
        "tools/notice.py": "\n".join(build_header("#", False)) + "\n# " + EXHIBIT_B + "\n",
        "vendor/upstream/lib.rs": "fn v() {}\n",
        "receipts/frozen/run.py": "print(1)\n",
        "notes.txt": "fn not_a_source() {}\n",
        "LICENSES.md": "## Retained licenses\n\n| Path | License |\n|---|---|\n"
                       "| `vendor/upstream` | MIT |\n\n"
                       "## Frozen evidence\n\n| Path | Pinned by |\n|---|---|\n"
                       "| `receipts/frozen` | a receipt |\n\n"
                       "## Derivatives\n\n| Path | Upstream |\n|---|---|\n"
                       "| `src/bare.rs` | not a skip |\n",
    }
    with tempfile.TemporaryDirectory(prefix="relicense-self-test-",
                                     ignore_cleanup_errors=True) as tmp:
        repo = Path(tmp)
        for rel, text in fixture.items():
            (repo / rel).parent.mkdir(parents=True, exist_ok=True)
            (repo / rel).write_text(text, encoding="utf-8", newline="\n")
        for args in (["init", "-q"], ["add", "-A"]):
            subprocess.run(["git", "-C", str(repo)] + args, check=True, capture_output=True)

        got = header_violations(repo)
        want = (["src/bare.rs", "src/short.rs"], ["tools/notice.py"])
        if got != want:
            raise AssertionError("planted defects not reported exactly: got %r, want %r" % (got, want))

        for rel in ("src/bare.rs", "src/short.rs"):
            _, _, out = process(repo / rel, "//", bare=False)
            (repo / rel).write_bytes(out.encode("utf-8"))
        notice = repo / "tools/notice.py"
        notice.write_text(notice.read_text(encoding="utf-8").replace(EXHIBIT_B, "repaired"),
                          encoding="utf-8", newline="\n")
        got = header_violations(repo)
        if got != ([], []):
            raise AssertionError("repaired fixture still fails: %r" % (got,))
    print("self-test passed: planted defects detected exactly; repaired fixture reached zero")
    return 0


def main():
    ap = argparse.ArgumentParser(
        description=CLI_DESCRIPTION,
        formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--repo", default=".", type=Path)
    g = ap.add_mutually_exclusive_group(required=True)
    g.add_argument("--dry-run", action="store_true")
    g.add_argument("--apply", action="store_true")
    g.add_argument("--audit", action="store_true")
    g.add_argument("--check", action="store_true",
                   help="exit 1 if an owned source lacks Exhibit A or carries Exhibit B")
    g.add_argument("--self-test", action="store_true",
                   help="prove --check fails on planted defects and passes once repaired")
    ap.add_argument("--bare", action="store_true",
                    help="Exhibit A with no copyright line (third-party-derived)")
    ap.add_argument("--retain-notice", action="store_true",
                    help="keep third-party copyright lines above the new "
                         "header (substantial derivatives: luggage, tucket, "
                         "cambium, meristem)")
    ap.add_argument("--only", default=None,
                    help="limit to paths under this prefix")
    ap.add_argument("--renormalize", action="store_true",
                    help="rewrite an existing Exhibit A header to shape C "
                         "(sweep plan P7); with --bare, keeps it copyright-free")
    args = ap.parse_args()

    repo = args.repo.resolve()
    if args.audit:
        cmd_audit(repo)
        return 0
    if args.check:
        return cmd_check(repo)
    if args.self_test:
        return self_test()

    if args.apply:
        status = subprocess.run(
            ["git", "-C", str(repo), "status", "--porcelain", "--untracked-files=no"],
            capture_output=True, text=True, check=True,
        ).stdout.splitlines()
        dirty = [l for l in status if Path(l[3:].strip().strip('"')).suffix in COMMENT]
        if args.only:
            dirty = [l for l in dirty
                     if Path(l[3:].strip().strip('"')).as_posix().startswith(args.only.replace("\\", "/"))]
        if dirty:
            print("refusing --apply: source files have uncommitted changes (invariant 7):")
            print("\n".join(dirty))
            return 2

    skips = load_ledger(repo)
    covered, _ = external_notices(repo)
    files = git_tracked(repo, list(COMMENT))
    changed = kept = skip_n = 0
    for rel in files:
        if rel.as_posix() in covered or skipped(rel, skips):
            skip_n += 1
            continue
        if args.only and not rel.as_posix().startswith(args.only):
            continue
        tok = COMMENT[rel.suffix]
        path = repo / rel
        try:
            did, why, out = process(path, tok, args.bare, args.retain_notice, args.renormalize)
        except (UnicodeDecodeError, OSError) as e:
            print("  SKIP (unreadable) %s: %s" % (rel, e))
            continue
        if not did:
            kept += 1
            continue
        changed += 1
        if args.dry_run:
            print("  %-24s %s" % (why, rel))
        else:
            path.write_bytes(out.encode("utf-8"))

    verb = "would change" if args.dry_run else "changed"
    print("\n%s: %d   already correct: %d   ledger-skipped: %d"
          % (verb, changed, kept, skip_n))
    return 0


if __name__ == "__main__":
    sys.exit(main())
