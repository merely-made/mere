# A selected rule and shape at a saved journal cursor

Both P6 tests and both existing P8 journal-reopen tests passed on Windows x64 on 2026-12-01.
The build used the lock with SHA-256 `d3a724109b823515d2fb0d61e6f491cf9d569ca852bd1f0f579a572da6c0bdf6`.

The directory-backed Pandect test loads a Turtle document whose relative IRIs resolve against
`https://example.org/page`. It records the resulting assertion in a session, then resolves the
retained local lens. The same canonical pack supplies its rule set and shape set. The rule names
the page's source. The shape requires a title on each page having that inferred predicate.

| Read | Expected observation |
| --- | --- |
| Held graph at the original cursor | Zero findings because the shape has no target |
| Held and inferred graph at that cursor | One missing-title finding on the page. Its inferred link has one ground premise and the authored rule IRI as its method |
| Fresh directory handle at the saved cursor | Equal journal revision identity, canonical selection bytes, rule digest, support and canonical SHACL report |
| Later cursor in the reopened session | The old key is stale. Fresh evaluation after the recorded title yields a conforming report |
| Same local pack with a zero-rule allowance | Typed rule-budget refusal during selection |

The test writes the subsequent title before it closes the original session. Replacing the
saved cursor with the current head would change both the revision and validation result.
The pack is read from disk again, and the derived layer is rebuilt against the reopened graph.

```powershell
$env:CARGO_TARGET_DIR = 'C:/t/cargo-targets/mere'
$env:CARGO_BUILD_BUILD_DIR = 'C:/t/cargo-targets/mere/build'
cargo test --locked --offline -p pandect --test p6_interpret_reopen --test p8_reopen -j 2
cargo test --locked --offline -p mere-shacl --lib -j 2
```

The native test uses the pinned directory backend and the shared test surface. The host reads
the local resource bytes. The production Turtle reader, pack resolver, rule evaluator,
indexed SHACL reader and journal replay form the path under test.
[Admission](sparql-rl-admission-20261201.md) and [evaluation](p6-sparql-rl-evaluation-20261201.md)
have separate W3C manifest receipts.
