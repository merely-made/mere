# P6 rule replay

## Evaluator

Version 1 records UTC Unix seconds and fractional nanoseconds with a random
UUID seed. The evaluator uses the retained timestamp for every `NOW()`
call. The derived rule set digest, rule position, algebra branch, solution
mapping and occurrence, and expression position scope generated values.
Labeled blank nodes use the string and the solution's identity, including
when successive expressions extend that solution. Unlabeled blank nodes
have a distinct identity per call. The SPARQL evaluator controls which
expression branches run.

A caller can detect volatile rules with
`ValidatedRuleSet::requires_replay_context()`. The keyed materializer
requires the retained context for those rules and validates the timestamp
before replacing a derived layer. One-off evaluation captures its own
inputs. Pure rules continue through the ordinary materializer.

```powershell
$env:CARGO_TARGET_DIR = 'C:/t/cargo-targets/mere'
$env:CARGO_BUILD_BUILD_DIR = 'C:/t/cargo-targets/mere/build'
cargo test --locked --offline -p mere --features query --test w3c_conformance -j 2 rules_eval -- --include-ignored --nocapture
```

Windows MSVC, `rustc 1.100.0 (0ef1bc386 2026-11-09)`, Mere base
`50b04e8ba8e911418e1e66b19fac8fa832235bb6` plus this replay implementation.
Cargo lock SHA-256
`d3a724109b823515d2fb0d61e6f491cf9d569ca852bd1f0f579a572da6c0bdf6`.
The run passed eight Rust tests, covering the seven focused controls and
all 75 manifest cases from Data Shapes
`e79670afeeff120e9b3671f3be0913f2055f1f74`. The manifest scores were
66/66 in `eval`, 4/4 in `eval2`, and 5/5 in `examples`, with zero quad
differences.

The replay controls round-trip the context through JSON, re-admit the same
rules, and permute the asserted input. The repeated evaluation reproduces
the same terms and outputs. A fresh context yields different identifiers,
as do independent one-off calls. Other controls check an exact fractional
timestamp, separation across callsites and rule sets, two corresponding
occurrences of the same path mapping, finite recursive evaluation, labeled
blank-node reuse across expressions, and blank-node separation across rows.
An unsupported context version fails deserialization. A keyed request with
no context fails before publication, and an invalid timestamp leaves the
prior complete layer readable.

## Directory journal

Pandect's `rule-replay` feature exposes `GraphSession::materialize_pin_rules`. The store
keys the replay record by session, cursor and journal digest. The first successful evaluation
that needs volatile inputs compares and sets the empty slot. A concurrent caller that loses
the write repeats its evaluation with the stored values before returning. Pure evaluations
and failed first attempts leave the slot empty.

```powershell
cargo test --locked --offline -p pandect --features rule-replay --test p6_interpret_reopen --test p8_reopen -j 2
```

All four P6 tests and both P8 tests passed on Windows. Two writable handles racing at the
same pin returned identical terms for a timestamp and three distinct UUID calls. An observer
reopened the original values from disk after a later journal edit. The later pin received a
different UUID. Controls refused a foreign session's pin, preserved a corrupt stored record
for diagnosis, and evaluated a pure rule through an observer without creating a replay slot.

The asserted-only SHACL reader also passed its 16 library tests. Its 98 Core verdicts and
graphs, 22 SPARQL verdicts and 15 applicable SPARQL graphs matched the previously scored
results for every fixture. The seven remaining SPARQL cases expect validation failure.
The two compact TSVs are in `Code/testing/engine-split/p6_rule_reopen`.
