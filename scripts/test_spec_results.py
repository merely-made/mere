import os
from pathlib import Path
import tomllib
import unittest
from unittest import mock

from spec_results import SPECS, Tally, counts, differences, results, suite_folder, written

PRINTED = """\
test w3c ... ROW\trdf11\tentailment\tengine\t47\t1\t0
LEAF\tengine\trdf/rdf11/rdf-turtle\tsyntax\t168\t0\t0
LEAF\tengine\trdf/rdf12/rdf-turtle/eval\teval\t31\t1\t0
LEAF\tparser\trdf/rdf12/rdf-turtle/eval\teval\t32\t0\t0
ROW\tjsonld11\ttoRdf\tengine\t455\t0\t13
SKIPREASON\tjsonld11\ttoRdf\tengine\t11\tjson-ld-1.0 only: outside the 1.1 profile
SKIPREASON\tjsonld11\ttoRdf\tengine\t1\tgeneralized RDF: blank predicates
SKIPREASON\tjsonld11\ttoRdf\tengine\t1\trejected only because a context lives outside the suite
OWL-MEASURE direct 9 9
OWL-MEASURE grammar 273 273
OWL-MEASURE rdf 5 5
OWL-MEASURE supplementary 16 16
OWL-MEASURE labels 244 273
OWL2-RL PositiveEntailmentTest pass 11 fail 16 outside 3
OWL2-RL ConsistencyTest pass 73 fail 0 outside 3
ROW\trdfa11\trdfa1.1/xhtml5 query\t177\t0
ROW\trdfa11\trdfa1.1/html5 query\t170\t0
SPARQL-RL eval2 4/4 (suite pin e79670af)
wellformed: 58/59
SHACL-INFERENCE pass 41 refused 7 fail 0
test framing ... frame: 89 passed, 1 failed, 2 skipped as JSON-LD 1.0 only
ROW\tshexTest\tvalidation\tshexc\t1308\t1\t0
ROW\tshexTest\tvalidation\tshexj\t1309\t0\t0
ROW\tshexTest\tschemas\tshex\t484\t0\t0
""".splitlines()

SHAPES = """\
kind\tfamily\tfixture\tconforms\treport_graph\tdetail
ROW\tcore\ta\tpass\tpass\t
ROW\tcore\tb\tpass\tskip\t
ROW\tcore\tc\tpass\tfail\t
ROW\tcore\td\terror\terror\t
ROW\tcore\te\tskip\tskip\tnot approved
""".splitlines()


class SpecResultsTests(unittest.TestCase):
    def test_counts(self):
        found = counts("", PRINTED)
        for name, row in {
            "engine rdf11 entailment": [47, 48],
            "engine rdf/rdf12/rdf-turtle/eval eval": [31, 32],
            "engine jsonld11 toRdf": [455, 457],
            "rdfa11 rdfa1.1/html5 query": [170, 170],
            "sparql-rl SPARQL-RL eval2": [4, 4],
            "sparql-rl wellformed": [58, 59],
            "shacl-inference": [41, 48],
            "jsonld frame": [89, 90],
            "shexc shexTest validation": [1308, 1309],
            "shexj shexTest validation": [1309, 1309],
            "shex shexTest schemas": [484, 484],
        }.items():
            self.assertEqual([found[name].passed, found[name].total], row, name)
        self.assertEqual(counts("shacl12-core", SHAPES), {"shacl12-core": Tally(passed=2, failed=2)})

    def test_skipped_is_not_failed(self):
        found = counts("", PRINTED)
        self.assertEqual(found["engine jsonld11 toRdf"], Tally(455, unsupported=1, untested=1))
        self.assertEqual(found["shacl-inference"], Tally(41, unsupported=7))
        self.assertEqual(found["owl2-rl PositiveEntailmentTest"], Tally(11, 16, outside_profile=3))
        self.assertEqual(found["engine rdf11 entailment"], Tally(47, 1))
        self.assertEqual(found["sparql-rl wellformed"], Tally(58, 1))
        self.assertEqual(found["jsonld frame"], Tally(89, 1))

    def test_unknown_skip_is_untested_and_excess_explanations_fail(self):
        row = "ROW\tjsonld11\ttoRdf\tengine\t1\t0\t1"
        reason = "SKIPREASON\tjsonld11\ttoRdf\tengine\t1\texpected N-Quads unreadable"
        self.assertEqual(counts("", [row, reason])["engine jsonld11 toRdf"], Tally(1, untested=1))
        with self.assertRaises(SystemExit):
            counts("", [row, reason, reason])
        with self.assertRaises(SystemExit):
            counts("", [row, reason.replace("\t1\t", "\t2\t")])

    def test_a_change_in_outcome_alone_fails_check(self):
        with mock.patch("spec_results.SPECS", [row for row in SPECS if row[0] == "owl2-profiles"]):
            data = dict(results(counts("", PRINTED), {"owl-test": ""}, "2026-12-29"))
        text = written(data)
        rows = tomllib.loads(text)["result"]
        self.assertEqual(len(rows), 6)
        old = rows[0]
        moved_label = text.replace("wpt_pass = 244", "wpt_pass = 243")
        self.assertIn("mere-owl-labels", next(differences(moved_label, data)))
        with self.assertRaises(SystemExit):
            counts("", PRINTED + ["OWL-MEASURE direct 9 9"])
        self.assertEqual(old["measured"]["wpt_total"], 106)
        self.assertEqual(old["outcomes"], dict(failed=16, outside_profile=6, unsupported=0, untested=0))
        self.assertFalse(list(differences(text.replace("12-29", "12-28"), data)))
        moved = text.replace("failed = 16", "failed = 15").replace("untested = 0", "untested = 1")
        self.assertEqual(len(list(differences(moved, data))), 1)
        with self.assertRaises(SystemExit):
            list(differences(text + text[text.index("[[result]]"):], data))

    def test_a_test_counts_once(self):
        found = counts("", PRINTED)
        with mock.patch("spec_results.SPECS", [row for row in SPECS if row[0] == "shex"]):
            row = dict(results(found, {"shexTest": "1d0111787140"}, "2026-12-25"))["shex"]
        self.assertEqual((row["wpt_pass"], row["wpt_total"]), (1792, 1793))

    def test_a_suite_that_did_not_run(self):
        with self.assertRaises(SystemExit):
            dict(results({}, {"rdf-tests": ""}, "2026-12-23"))

    def test_where_the_suites_are(self):
        with mock.patch.dict(os.environ, clear=False):
            os.environ.pop("W3C_SUITES_DIR", None)
            os.environ.pop("MERE_DATA_SHAPES_DIR", None)
            self.assertEqual(suite_folder("rdf-tests").parts[-2:], ("paredros", "rdf-tests"))
            self.assertEqual(suite_folder("owl-test").parts[-2:], ("crates", "owl-test"))
            os.environ["W3C_SUITES_DIR"] = "suites"
            self.assertEqual(suite_folder("rdf-tests"), Path("suites/rdf-tests"))
            os.environ["MERE_DATA_SHAPES_DIR"] = "shapes"
            self.assertEqual(suite_folder("data-shapes"), Path("shapes"))

    def test_the_file(self):
        file = tomllib.loads(written({"shacl": {"on": "2026-12-23", "wpt_pass": 3}}))
        self.assertEqual(file["schema"], "merely.spec-results/v1")
        self.assertEqual(
            file["result"],
            [{"spec": "shacl", "measured": {"on": "2026-12-23", "wpt_pass": 3}}],
        )


if __name__ == "__main__":
    unittest.main()
