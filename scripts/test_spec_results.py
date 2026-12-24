import tomllib
import unittest

from spec_results import counts, results, written

PRINTED = """\
test w3c ... ROW\trdf11\tentailment\tengine\t0\t0\t48
LEAF\tengine\trdf/rdf11/rdf-turtle\tsyntax\t168\t0\t0
LEAF\tengine\trdf/rdf12/rdf-turtle/eval\teval\t31\t1\t0
LEAF\tparser\trdf/rdf12/rdf-turtle/eval\teval\t32\t0\t0
ROW\tjsonld11\ttoRdf\tengine\t455\t0\t13
SKIPREASON\tjsonld11\ttoRdf\tengine\t11\tjson-ld-1.0 only: outside the 1.1 profile
SKIPREASON\tjsonld11\ttoRdf\tengine\t1\texpected N-Quads unreadable
ROW\trdfa11\trdfa1.1/xhtml5 query\t177\t0
ROW\trdfa11\trdfa1.1/html5 query\t170\t0
RDFS graph positives 7/7; graph negatives 5/5; outside consistency 10, datatype 2
SPARQL-RL eval2 4/4 (suite pin e79670af)
wellformed: 58/59
SHACL-INFERENCE pass 41 refused 7 fail 0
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
            "engine rdf11 entailment": [12, 48],
            "engine rdf/rdf12/rdf-turtle/eval eval": [31, 32],
            "engine jsonld11 toRdf": [455, 457],
            "rdfa11 rdfa1.1/html5 query": [170, 170],
            "sparql-rl SPARQL-RL eval2": [4, 4],
            "sparql-rl wellformed": [58, 59],
            "shacl-inference": [41, 48],
        }.items():
            self.assertEqual(found[name], row, name)
        self.assertEqual(counts("shacl12-core", SHAPES), {"shacl12-core": [2, 4]})

    def test_a_suite_that_did_not_run(self):
        with self.assertRaises(SystemExit):
            dict(results({}, {"rdf-tests": ""}, "2026-12-23"))

    def test_the_file(self):
        file = tomllib.loads(written({"shacl": {"on": "2026-12-23", "wpt_pass": 3}}))
        self.assertEqual(file["schema"], "merely.spec-results/v1")
        self.assertEqual(
            file["result"],
            [{"spec": "shacl", "measured": {"on": "2026-12-23", "wpt_pass": 3}}],
        )


if __name__ == "__main__":
    unittest.main()
