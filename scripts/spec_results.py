#!/usr/bin/env python3
"""Run W3C's test suites over Mere and write the counts to spec-results.toml.

    python scripts/spec_results.py [--check]

merelyllc.com's list of standards reads that file. --check changes nothing and
fails when the file and the run disagree. Mere's tests and this script look for the
suites in the same places.
"""

import argparse
from collections import defaultdict
from dataclasses import dataclass
import datetime
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parent.parent
FILE = ROOT / "spec-results.toml"
HEAD = """# How many of W3C's tests Mere passes, for the public list of standards
# (merelyllc.com content/specs.toml, measured_from).
# scripts/spec_results.py runs the suites and writes this file.
schema = "merely.spec-results/v1"
"""

# The suites that are not in paredros, as in crates/graph/test-suites.
ELSEWHERE = {"microdata-rdf", "owl-test"}

IGNORED = "-- --include-ignored --nocapture"
SHACL = "cargo run -q -p mere-shacl --example shacl_core_suite --"
RUNS = [
    ("", "cargo test -p mere --features query --test w3c_conformance --test page_markup"
         f" --test sparql_rl_admission {IGNORED}"),
    ("", f"cargo test -p mere-jsonld --test w3c {IGNORED} framing"),
    ("", f"cargo test -p mere-shacl --test inference_rules {IGNORED}"),
    ("shacl10-core", f"{SHACL} --edition 1.0 data-shapes-test-suite/tests/core"),
    ("shacl10-sparql", f"{SHACL} --edition 1.0 data-shapes-test-suite/tests/sparql"),
    ("shacl12-core", f"{SHACL} shacl12-test-suite/tests/core"),
    ("shacl12-sparql", f"{SHACL} shacl12-test-suite/tests/sparql"),
    ("shacl12-node-expr", f"{SHACL} shacl12-test-suite/tests/node-expr"),
    ("", f"cargo test -p mere-shex --lib {IGNORED} tests::suite"),
]

# The specification, its suite, what is counted, and the names in `counts` that add up to it.
SPECS = [
    ("rdf12-n-triples", "rdf-tests", "RDF 1.1 and 1.2, syntax and canonical form",
     r"engine rdf/rdf1[12]/rdf-n-triples\b.*"),
    ("rdf12-n-quads", "rdf-tests", "RDF 1.1 and 1.2, syntax and canonical form",
     r"engine rdf/rdf1[12]/rdf-n-quads\b.*"),
    ("rdf12-turtle", "rdf-tests", "RDF 1.1 and 1.2, syntax and evaluation",
     r"engine rdf/rdf1[12]/rdf-turtle\b.*"),
    ("rdf12-trig", "rdf-tests", "RDF 1.1 and 1.2, syntax and evaluation",
     r"engine rdf/rdf1[12]/rdf-trig\b.*"),
    ("rdf12-xml", "rdf-tests", "RDF 1.1 and 1.2, syntax and evaluation",
     r"engine rdf/rdf1[12]/rdf-xml\b.*"),
    ("rdf12-semantics", "rdf-tests", "RDF 1.1 and 1.2, entailment and consistency",
     r"engine rdf1[12] entailment"),
    ("sparql12-query", "rdf-tests", "SPARQL 1.0, 1.1 and 1.2, syntax and query evaluation",
     r"parser (sparql11-query|sparql1[02]) syntax|engine (sparql11-query|sparql1[02]) query-eval"),
    ("sparql12-update", "rdf-tests", "SPARQL 1.1 and 1.2, syntax and update evaluation",
     r"parser sparql11-update syntax|engine (sparql11-update|sparql12) update-eval"),
    ("sparql12-federated-query", "rdf-tests", "SPARQL 1.1",
     r"engine sparql/sparql11/service federated"),
    ("sparql12-results-json", "rdf-tests", "SPARQL 1.1",
     r"engine sparql/sparql11/json-res .*"),
    ("sparql12-results-csv-tsv", "rdf-tests", "SPARQL 1.1",
     r"engine sparql/sparql11/csv-tsv-res .*"),
    ("json-ld11", "json-ld-api", "toRdf", r"engine jsonld11 toRdf"),
    ("json-ld11-api", "json-ld-api",
     "expand, compact, flatten, toRdf, fromRdf, HTML and remote documents",
     r"engine jsonld11 .*"),
    ("json-ld11-framing", "json-ld-framing", "the tests for JSON-LD 1.1", r"jsonld frame"),
    ("rdf-canon", "rdf-canon", "evaluation, issued identifiers and refusal", r"engine rdfc10 .*"),
    ("rdfa-core", "rdfa.github.io", "RDFa 1.1 in HTML, XHTML, SVG and XML", r"rdfa11 .* query"),
    ("rdfa-lite", "rdfa.github.io", "RDFa 1.1 Lite", r"rdfa11 rdfa1\.1-lite/.* query"),
    ("html-rdfa", "rdfa.github.io", "RDFa 1.1 in HTML 4 and 5", r"rdfa11 .*/html.* query"),
    ("xhtml-rdfa", "rdfa.github.io", "RDFa 1.1 in XHTML 1 and 5", r"rdfa11 .*/xhtml.* query"),
    ("microdata-rdf", "microdata-rdf", "evaluation and negative syntax", r"microdata .*"),
    ("shacl", "data-shapes", "SHACL 1.0 Core and SPARQL, verdicts and reports", r"shacl10-.*"),
    ("shacl12-core", "data-shapes", "the approved tests, verdicts and reports", r"shacl12-core"),
    ("shacl12-sparql", "data-shapes", "the approved tests, verdicts and reports", r"shacl12-sparql"),
    ("shacl12-node-expr", "data-shapes", "expressions by themselves and in shapes",
     r"shacl12-node-expr"),
    ("shacl12-inference-rules", "data-shapes", "inference and validation with SHACL rule sets",
     r"shacl-inference"),
    # A test of validation counts once, though its schema is read as ShExC and as ShExJ.
    ("shex", "shexTest", "validation, schemas, negative syntax and negative structure",
     r"shexc? shexTest .*"),
    ("sparql12-rl", "data-shapes", "syntax, well-formedness, stratification and evaluation",
     r"sparql-rl .*"),
    ("owl2-profiles", "owl-test", "OWL 2 RL, entailment and consistency cases of profile-RL.rdf",
     r"owl2-rl .*"),
]


@dataclass
class Tally:
    passed: int = 0
    failed: int = 0
    unsupported: int = 0
    outside_profile: int = 0
    untested: int = 0

    @property
    def total(self):
        return self.passed + self.failed + self.unsupported + self.outside_profile + self.untested


def counts(prefix, lines):
    """Partition the observations in the published denominator, once per test."""
    found = defaultdict(Tally)
    unexplained = defaultdict(int)

    def add(name, passed, failed, *, skipped=0, unsupported=0, outside=0):
        row = found[name]
        row.passed += int(passed)
        row.failed += int(failed)
        row.untested += int(skipped)
        unexplained[name] += int(skipped)
        row.unsupported += int(unsupported)
        row.outside_profile += int(outside)

    for line in lines:
        if prefix:
            row = line.split("\t")
            if row[0] == "ROW" and row[3] != "skip":
                right = row[3] == "pass" and row[4] in ("pass", "skip")
                add(prefix, right, not right)
        elif m := re.search(r"LEAF\t(\w+)\t(\S+)\t(\S+)\t(\d+)\t(\d+)\t(\d+)", line):
            add(f"{m[1]} {m[2]} {m[3]}", m[4], m[5], skipped=m[6])
        elif m := re.search(r"ROW\t(\S+)\t(\S+)\t(\w+)\t(\d+)\t(\d+)\t(\d+)", line):
            add(f"{m[3]} {m[1]} {m[2]}", m[4], m[5], skipped=m[6])
        elif m := re.search(r"SKIPREASON\t(\S+)\t(\S+)\t(\w+)\t(\d+)\t(.+)", line):
            # ROW already counted the skips. An unclassified skip remains untested.
            name = f"{m[3]} {m[1]} {m[2]}"
            number, why = int(m[4]), m[5]
            row = found[name]
            unexplained[name] -= number
            if unexplained[name] < 0:
                sys.exit(f"{name}: more explained skips than skipped cases")
            if why.startswith("json-ld-1.0 only:"):
                # As before, 1.0-only tests are not part of the 1.1 suite we report.
                row.untested -= number
            elif why == "generalized RDF: blank predicates":
                row.untested -= number
                row.unsupported += number
        elif m := re.search(r"ROW\t(\S+)\t([^\t]+)\t(\d+)\t(\d+)$", line):
            add(f"{m[1]} {m[2]}", m[3], m[4])
        elif m := re.search(r"(syntax|wellformed|stratification|SPARQL-RL \w+):? (\d+)/(\d+)", line):
            if int(m[2]) > int(m[3]):
                sys.exit(f"{m[1]}: more passes than tests")
            add(f"sparql-rl {m[1]}", m[2], int(m[3]) - int(m[2]))
        elif m := re.search(r"OWL-MEASURE (\w+) (\d+) (\d+)$", line):
            if int(m[2]) > int(m[3]) or m[1] not in OWL or f"owl {m[1]}" in found:
                sys.exit(f"unexpected OWL count: {line}")
            add(f"owl {m[1]}", m[2], int(m[3]) - int(m[2]))
        elif m := re.search(r"OWL2-RL (\w+) pass (\d+) fail (\d+) outside (\d+)", line):
            add(f"owl2-rl {m[1]}", m[2], m[3], outside=m[4])
        elif m := re.search(r"\bframe: (\d+) passed, (\d+) failed", line):
            add("jsonld frame", m[1], m[2])
        elif m := re.search(r"SHACL-INFERENCE pass (\d+) refused (\d+) fail (\d+)", line):
            add("shacl-inference", m[1], m[3], unsupported=m[2])
    return found


def suite_folder(name):
    if name == "data-shapes" and (folder := os.environ.get("MERE_DATA_SHAPES_DIR")):
        return Path(folder)
    if folder := os.environ.get("W3C_SUITES_DIR"):
        return Path(folder) / name
    git = ["git", "rev-parse", "--path-format=absolute", "--git-common-dir"]
    done = subprocess.run(git, cwd=ROOT, text=True, capture_output=True, check=True)
    main = Path(done.stdout.strip()).parent
    if name in ELSEWHERE:
        return main.parent.parent / "crates" / name
    return main.with_name("paredros") / name


def run():
    found = {}
    for prefix, command in RUNS:
        command = command.split()
        if prefix:
            command[-1] = str(suite_folder("data-shapes") / command[-1])
        print(prefix or " ".join(command[:4]), file=sys.stderr)
        done = subprocess.run(command, cwd=ROOT, text=True, encoding="utf-8",
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if done.returncode:
            sys.exit("\n".join((done.stdout + done.stderr).splitlines()[-40:]))
        found.update(counts(prefix, done.stdout.splitlines()))
    return found


def revision(suite):
    """The commit that a suite is at. Paredros lists them in suites.toml."""
    listed = suite.with_name("suites.toml")
    if listed.exists():
        for row in tomllib.loads(listed.read_text("utf-8"))["suite"]:
            if row["path"] == suite.name:
                return row["commit"][:12]
    done = subprocess.run(["git", "-C", str(suite), "rev-parse", "--short=12", "HEAD"],
                          text=True, capture_output=True)
    return done.stdout.strip()


OWL = {
    "supplementary": "Additional conclusions beyond the RL pack, with support checks",
    "direct": "Direct Semantics, nine observations outside the RL run",
    "rdf": "RDF-Based Semantics, five of those nine observations",
    "labels": "EL, QL and RL agreement with original profile labels, including explicit negatives",
    "grammar": "EL, QL and RL judgments against reviewed OWL 2 Profiles expectations",
}


def results(found, revisions, today):
    for spec, suite, what, names in SPECS:
        rows = [row for name, row in found.items() if re.fullmatch(names, name)]
        if not rows:
            sys.exit(f"{spec}: no runner printed a row for it")
        yield spec, {
            "on": today,
            "scope": f"{suite} {revisions[suite]}".strip() + f": {what}",
            "engine": "mere",
            "wpt_pass": sum(row.passed for row in rows),
            "wpt_total": sum(row.total for row in rows),
            "outcomes": {
                key: sum(getattr(row, key) for row in rows)
                for key in ("failed", "unsupported", "outside_profile", "untested")
            },
        }

        if spec == "owl2-profiles":
            for key, description in OWL.items():
                tally = found.get(f"owl {key}")
                if not tally or not tally.total:
                    sys.exit(f"missing OWL measurement: {key}")
                engine = f"mere-owl-{key}"
                yield (spec, engine), {
                    "on": today, "scope": f"{suite}: {description}", "engine": engine,
                    "wpt_pass": tally.passed, "wpt_total": tally.total,
                }


def written(measured):
    def value(it):
        return str(it) if isinstance(it, int) else f'"{it}"'

    text = HEAD
    for key, row in measured.items():
        spec = key[0] if isinstance(key, tuple) else key
        fields = ", ".join(f"{key} = {value(it)}" for key, it in row.items() if key != "outcomes")
        text += f'\n[[result]]\nspec = "{spec}"\nmeasured = {{ {fields} }}\n'
        if "outcomes" in row:
            counts_text = ", ".join(f"{key} = {it}" for key, it in row["outcomes"].items())
            text += f"outcomes = {{ {counts_text} }}\n"
    return text


def differences(text, new):
    """Compare the entire file, allowing only the date of a measurement to differ."""
    file = tomllib.loads(text)
    if file.get("schema") != "merely.spec-results/v1":
        sys.exit("expected merely.spec-results/v1")
    old = {}
    for row in file["result"]:
        spec = (row["spec"], row["measured"]["engine"])
        if spec in old:
            sys.exit(f"{spec}: duplicate result")
        old[spec] = {**row, "measured": {**row["measured"], "on": ""}}
    current = {(row["spec"], row["measured"]["engine"]): row for row in tomllib.loads(written(new))["result"]}
    for row in current.values():
        row["measured"]["on"] = ""
    for spec in {**old, **current}:
        if old.get(spec) != current.get(spec):
            yield f"{spec}: the file has {old.get(spec)}, the run {current.get(spec)}"


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for variable in ("W3C_SUITES_DIR", "MERE_DATA_SHAPES_DIR"):
        if folder := os.environ.get(variable):
            os.environ[variable] = str(Path(folder).resolve())
    revisions = {suite: revision(suite_folder(suite)) for _, suite, _, _ in SPECS}
    new = dict(results(run(), revisions, datetime.date.today().isoformat()))
    if not check:
        FILE.write_text(written(new), encoding="utf-8", newline="\n")
        return
    differ = list(differences(FILE.read_text("utf-8"), new))
    for message in differ:
        print(message)
    sys.exit(bool(differ))


if __name__ == "__main__":
    main()
