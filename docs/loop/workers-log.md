# Workers log

One line per worker: name, task, role, template, brief, result. Workers are fresh each round.

| Worker | Task | Role | Template | Brief | Result |
|--|--|--|--|--|--|
| spl25-locks-tests | SPL-25 locks | tests first | opus-high | briefs/spl25-locks-tests.md | 3 red tests + seam; gate filter catalog_is_free_while |
| spl25-locks-code | SPL-25 locks | code | sol-high | briefs/spl25-locks-code.md | done; lock moves + cache_ready identity guard (L14); quick gate pass |
| gate-baseline4 | all | full gate, clean worktree @110d1ff | bash | - | PASSED: core 454, pytest rust 133/py 149, frontend ok; clippy --workspace --all-targets clean on macOS |
| spl25-locks-review | SPL-25 locks | review | astra-xhigh | briefs/spl25-locks-review.md | verdict fix: R1 P1 (unbounded joins in test helper); prod changes clean |
| spl25-locks-fix1 | SPL-25 locks | fix R1 | sol-high | briefs/spl25-locks-fix1.md | done; bounded joins; mutations fail in 0.3s; gate pass |
| spl25-locks-recheck1 | SPL-25 locks | recheck | astra-xhigh | briefs/spl25-locks-recheck1.md | R1 fixed, no new findings, verdict ship |
| spl25-hardening-tests | SPL-25 hardening | tests first (red evidence) | opus-medium | briefs/spl25-hardening-tests.md | done; M1+M1b hang, M1 false pass, M2 hang, M3 false pass |
| spl25-hardening-code | SPL-25 hardening | code | sol-high | briefs/spl25-hardening-code.md | done; M1-M3 fail in <=10s; gate pass |
| spl25-hardening-review | SPL-25 hardening | review | astra-xhigh | briefs/spl25-hardening-review.md | verdict fix: R1 P2 engine eviction, R2 P2 saturation unproven |
| spl25-hardening-fix1 | SPL-25 hardening | fix R1 R2 | sol-high | briefs/spl25-hardening-fix1.md | done; both fixed test-only; mutations fail bounded |
| spl25-hardening-recheck1 | SPL-25 hardening | recheck | astra-xhigh | briefs/spl25-hardening-recheck1.md | R1 R2 fixed, no new findings, verdict ship |
| spl25-lint-code | SPL-25 #52 lint | code | terra-medium | briefs/spl25-lint-code.md | done; core matrix runs workspace all-targets clippy; quick gate pass |
| spl25-vis-code | SPL-25 #45 visibility | code | terra-medium | briefs/spl25-vis-code.md | done; architecture gate pass |
| spl25-small-review | SPL-25 #52 #45 | review | sol-high | briefs/spl25-small-review.md | ship, no findings; found architecture test red at HEAD (filter ran 0 tests) |
| spl25-arch-fix | SPL-25 locks follow-up | code | terra-medium | briefs/spl25-arch-fix.md | done; runtime fixtures; red proof ok |
| spl25-arch-review | SPL-25 locks follow-up | review | sol-high | briefs/spl25-arch-review.md | ship, no findings |
| spl21-tests | SPL-21 sort ties | tests first | opus-high | briefs/spl21-tests.md | done; 5 tests fail 10/10; width case needed ruling (L22, L23) |
| gate-mid | all | full gate, clean worktree @18cb8f6 | bash | - | PASSED: core lib ok. 461 passed, pytest rust 133/py 149, frontend ok |
| spl21-code | SPL-21 sort ties | code | sol-xhigh | briefs/spl21-code.md | done; rowid late fetch; core 504, pytest 121/137; L22/L24 pass |
| spl21-review | SPL-21 sort ties | review | astra-max | briefs/spl21-review.md | verdict fix: R1 P1 unstable non-rowwise SQL fallback; R2 P2 stats identity |
| spl21-fix1 | SPL-21 sort ties | fix R1 R2 | sol-xhigh | briefs/spl21-fix1.md | done; L27 all-column fallback, canonical stats id; core 508 |
| spl21-recheck1 | SPL-21 sort ties | recheck | astra-max | briefs/spl21-recheck1.md | R1 R2 fixed; new R3 P1 NOCASE collation; verdict fix |
| spl21-fix2 | SPL-21 sort ties | fix R3 | sol-high | briefs/spl21-fix2.md | done; COLLATE binary VARCHAR tie-breaks; core 510 |
| spl21-recheck2 | SPL-21 sort ties | recheck | astra-max | briefs/spl21-recheck2.md | R3 fixed; R4 P2 conditional (accepted, L29) |
| spl19-tests | SPL-19 downloads | tests first | opus-high | briefs/spl19-tests.md | done; 3 Rust + 6 frontend red; self-test plan |
| gate-spl21 | SPL-21 | full gate, clean worktree @b45c601 | bash | - | PASSED: pytest rust 133/py 149, frontend ok |
| spl19-code | SPL-19 downloads | code | opus-high | briefs/spl19-code.md | done; self-test exit 0 locally; gates green |
| spl19-review | SPL-19 downloads | review | astra-xhigh | briefs/spl19-review.md | verdict fix: R1 P1 cleanup ownership; R2-R4 P2 |
| spl19-fix1 | SPL-19 downloads | fix R1-R4 | sol-high | briefs/spl19-fix1.md | done; mutation shown; self-test ok |
| spl19-recheck1 | SPL-19 downloads | recheck | astra-xhigh | briefs/spl19-recheck1.md | R1-R4 fixed; no new; verdict ship |
| spl23-analysis | SPL-23 security | analysis | opus-max | briefs/spl23-analysis.md | done; 0 P0, 5 P1 (2 deferred), 12 P2; 6 batches |
| gate-spl19 | SPL-19 | full gate, clean worktree @39cff4b | bash | - | PASSED: pytest rust 133/py 149, frontend ok |
| spl23-b1-tests | SPL-23 b1 CI supply chain | tests first | haiku-high | briefs/spl23-b1-tests.md | done; 5 of 8 red |
| spl23-b1-code | SPL-23 b1 CI supply chain | code | sol-medium | briefs/spl23-b1-code.md | done; 7/8 pytest (1 test false positive, L34); frontend + CLI 2.12.1 ok |
| spl23-b1-testfix | SPL-23 b1 | test false positive | haiku-high | briefs/spl23-b1-testfix.md | done; 8/8; 3 negative proofs |
| spl23-b1-review | SPL-23 b1 | review | astra-high | briefs/spl23-b1-review.md | verdict fix: P1 bundle cwd; 2 P2 test gaps |
| spl23-b1-fix1 | SPL-23 b1 | fix P1 + 2xP2 | sol-medium | briefs/spl23-b1-fix1.md | done; real root build exit 0; 20 controls |
| spl23-b1-recheck1 | SPL-23 b1 | recheck | astra-high | briefs/spl23-b1-recheck1.md | f1,f3 fixed; f2 open (escaped keys); run-block FP; verdict fix |
| spl23-b1-fix2 | SPL-23 b1 | fix f2 via YAML parse | sol-medium | briefs/spl23-b1-fix2.md | done; 27 pass; quick ok |
| spl23-b1-recheck2 | SPL-23 b1 | recheck | astra-high | briefs/spl23-b1-recheck2.md | all fixed; 48 YAML probes; verdict ship |
| spl23-b2-tests | SPL-23 b2 XLSX budget | tests first | opus-high | briefs/spl23-b2-tests.md | done; 4 red, 3 guards |
| spl23-b2-code | SPL-23 b2 XLSX budget | code | sol-high | briefs/spl23-b2-code.md | done; core 518; +3 ms open |
| spl23-b2-review | SPL-23 b2 | review | astra-xhigh | briefs/spl23-b2-review.md | blocked by OpenAI cyber filter, no report (L38) |
| spl23-b2-review2 | SPL-23 b2 | review (replacement) | opus-high | briefs/spl23-b2-review.md | verdict fix: P0 rels relocation; P1 cell buffering; 3 P2; SEC-18 found |
| spl23-b2-fix1 | SPL-23 b2 | fix P0 P1 P2s | opus-high | briefs/spl23-b2-fix1.md | done; all fixed with tests; core lib 480 |
| spl23-b2-recheck1 | SPL-23 b2 | recheck | opus-high | briefs/spl23-b2-recheck1.md | P0 + P2s fixed; P1 open (split events); N1 P1 to 2b; N2 N3 P2; verdict fix |
| spl23-b2-fix2 | SPL-23 b2 | fix P1 N2 N3 | opus-high | briefs/spl23-b2-fix2.md | done; element cap via quick-xml tee; core 534 |
| spl23-b2-recheck2 | SPL-23 b2 | recheck | opus-high | briefs/spl23-b2-recheck2.md | split + N2 N3 fixed; P1-a desync; P1-b uniqueCount abort; P1-c width; verdict fix |
| spl23-b2-fix3 | SPL-23 b2 | fix P1-a P1-b P2-b | opus-high | briefs/spl23-b2-fix3.md | done; 384-case differential; core 538; flagged definedName |
| spl23-b2-fix4 | SPL-23 b2 | workbook.xml limit | sonnet-medium | briefs/spl23-b2-fix4.md | done; red then green; full core pass |
| spl23-b2-recheck3 | SPL-23 b2 | recheck | opus-high | briefs/spl23-b2-recheck3.md | all prior fixed; no new desync; P1-d OLE polyglot; P2-c; verdict fix |
| spl23-b2-fix5 | SPL-23 b2 | OLE reject + 1536 cases | sonnet-medium | briefs/spl23-b2-fix5.md | done; core 540 |
| spl23-b2-recheck4 | SPL-23 b2 | recheck | opus-high | briefs/spl23-b2-recheck4.md | verdict ship; P2-d (422 mapping test) to 2b |
| spl19-live-fix | SPL-19 live regression | diagnose + fix | opus-high | briefs/spl19-live-fix.md | done; harness out of date; live green |
| spl19-live-review2 | SPL-19 live fix | review | astra-medium | briefs/spl19-live-review.md | verdict fix: 2 P2 (status race; repeat-export friction) |
| spl19-live-fix2 | SPL-19 live | fix 2 P2 | opus-high | briefs/spl19-live-fix2.md | done; trigger resets to choices; clock-paused harness |
| spl19-live-recheck1 | SPL-19 live | recheck | astra-medium | briefs/spl19-live-recheck1.md | verdict ship |
| spl23-b2b-tests | SPL-23 b2b import memory | tests first | opus-high | briefs/spl23-b2b-tests.md | done; 5 red 2 green; seams |
| spl23-b2b-code | SPL-23 b2b | code | sol-high | briefs/spl23-b2b-code.md | done; 64-col measure batches; core 551; wide 2.08 GiB RSS accepted (L52) |
| spl23-b2b-review | SPL-23 b2b | review | opus-high | briefs/spl23-b2b-review.md | stopped: diff still changing (L51) |
| spl23-b2b-review2 | SPL-23 b2b | review | opus-high | briefs/spl23-b2b-review.md | verdict fix: P1 appender holds text (6.7 GiB fp); 3 P2 |
| spl23-b2b-fix1 | SPL-23 b2b | fix P1-1 P2s | opus-high | briefs/spl23-b2b-fix1.md | P2s fixed; flush + 1 GiB in; target missed (4x Rust-side); core 558 |
| spl23-b2b-fix2 | SPL-23 b2b | CELL_TEXT 256 MiB | haiku-high | briefs/spl23-b2b-fix2.md | done; CSV hint in 422 |
| spl23-b2b-recheck1 | SPL-23 b2b | recheck | opus-high | briefs/spl23-b2b-recheck1.md | P1-1 fixed; new N1 multi-sheet 2.88 GiB; N2 dup r; verdict fix |
| spl23-b2b-fix3 | SPL-23 b2b | per-import budget, dup r | opus-high | briefs/spl23-b2b-fix3.md | done; 8-sheet 422 at 1.32 GiB; core 561 |
| spl23-b2b-recheck2 | SPL-23 b2b | recheck | opus-high | briefs/spl23-b2b-recheck2.md | verdict ship; N5 (node retention) and N6 (cache left on disk) to SPL-24 |
| spl23-b3-tests | SPL-23 b3 shell start-up | tests first | opus-high | briefs/spl23-b3-tests.md | done; 5 red + 4 guards |
| spl23-b3-code | SPL-23 b3 | code | opus-high | briefs/spl23-b3-code.md | done; gates green; debug self-test fails at CSP step |
| spl23-b3-review | SPL-23 b3 | review | opus-high | briefs/spl23-b3-review.md | verdict fix: P1 debug self-test; P2s |
| spl23-b3-fix1 | SPL-23 b3 | fix P1 + P2-1 | sonnet-medium | briefs/spl23-b3-fix1.md | done; dev self-test exit 0 |
| spl23-b3-recheck1 | SPL-23 b3 | recheck | opus-high | briefs/spl23-b3-recheck1.md | verdict ship; dev + bundled-mode self-test exit 0 |
| spl23-b4-tests | SPL-23 b4 DuckDB hardening | tests first | opus-high | briefs/spl23-b4-tests.md | done; 10 red + 2 guards; rulings L59 |
| spl23-b4-code | SPL-23 b4 | code | opus-high | briefs/spl23-b4-code.md | done; 10 green; core full pass |
| spl23-b4-review | SPL-23 b4 | review | opus-high | briefs/spl23-b4-review.md | ship; 3 P2; gate full PASSED |
| spl23-b4-fix1 | SPL-23 b4 | P2-2 spill Arc, P2-3 cap | sonnet-medium | briefs/spl23-b4-fix1.md | done; gates green |
| spl23-b4-recheck1 | SPL-23 b4 | recheck | opus-high | briefs/spl23-b4-recheck1.md | ship; N1 test gap accepted (L61) |
| spl23-b5-tests | SPL-23 b5 logs + dev servers | tests first | sonnet-medium | briefs/spl23-b5-tests.md | done; 4 red + dev_app stub |
| spl23-b5-code | SPL-23 b5 | code | sonnet-medium | briefs/spl23-b5-code.md | done; 4 green |
| spl23-b5-review | SPL-23 b5 | review | opus-high | briefs/spl23-b5-review.md | ship; 4 P2; gate full PASSED |
| spl23-b5-fix1 | SPL-23 b5 | P2-1/2/4 | sonnet-medium | briefs/spl23-b5-fix1.md | done; gates green |
| spl23-b5-recheck1 | SPL-23 b5 | recheck | opus-high | briefs/spl23-b5-recheck1.md | ship; 2 nits |
| spl23-b6a-tests | SPL-23 b6a deps + audit | tests first | sonnet-medium | briefs/spl23-b6a-tests.md | done; 11 red |
| spl23-b6a-code | SPL-23 b6a | code | opus-high | briefs/spl23-b6a-code.md | done; gate full PASSED; audits clean; SBOM to SPL-27 |
| spl23-b6a-review | SPL-23 b6a | review | opus-high | briefs/spl23-b6a-review.md | ship; 4 P2 accepted (L66); blocked once on an rm prompt, declined |
| spl23-b6b-tests | SPL-23 b6b calamine/zip bump | tests first | sonnet-medium | briefs/spl23-b6b-tests.md | done; 4 red; zip fix 9.0.5 |
| spl23-b6b-code | SPL-23 b6b | code | opus-high | briefs/spl23-b6b-code.md | done; 3 new parse paths bounded; gate full PASSED; CRLF fix (L70) |
| spl23-b6b-review | SPL-23 b6b | security review | opus-high | briefs/spl23-b6b-review.md | ship + N1 P1 (nesting, since b2) + 3 P2 |
| spl23-b6b-fix1 | SPL-23 b6b | N1 depth cap + P2s | opus-high | briefs/spl23-b6b-fix1.md | done; N1 422 at 11 MB; P2-b 0.06 s |
| spl23-b6b-recheck1 | SPL-23 b6b | recheck | opus-high | briefs/spl23-b6b-recheck1.md | fix: N1b long tag names 3.06 GiB |
| spl23-b6b-fix2 | SPL-23 b6b | N1b name cap | opus-medium | briefs/spl23-b6b-fix2.md | done; repro 422 at 13.5 MB |
| spl23-b6b-recheck2 | SPL-23 b6b | recheck | opus-high | briefs/spl23-b6b-recheck2.md | ship; variants within +24 MiB |
| spl27-tests | SPL-27 packaging | tests first | sonnet-medium | briefs/spl27-tests.md | done; 11 red + 4 guards |
| spl27-code | SPL-27 | code | opus-high | briefs/spl27-code.md | done; 11 green; debug bundle self-test exit 0 under hardened runtime |
| spl27-review | SPL-27 | review | opus-high | briefs/spl27-review.md | ship; 6 P2 + 2 nits to fix (L75) |
| spl27-fix1 | SPL-27 | P2s + nits | sonnet-medium | briefs/spl27-fix1.md | done; 79 pytest |
| spl27-recheck1 | SPL-27 | recheck | opus-high | briefs/spl27-recheck1.md | ship; 2 nits |
| spl27-fix2 | SPL-27 | fail-closed script | haiku-high | briefs/spl27-fix2.md | done; 80 pytest |
| spl20-tests | SPL-20 xlsx row limit | tests first | sonnet-medium | briefs/spl20-tests.md | done; 4 red |
| spl20-code | SPL-20 | code | sol-medium | briefs/spl20-code.md | done; all gates pass |
| spl20-review | SPL-20 | review | opus-high | briefs/spl20-review.md | ship; 3 P2 to fix (L78) |
| spl20-fix1 | SPL-20 | 3 P2 | sonnet-medium | briefs/spl20-fix1.md | done; mutation-checked |
| spl20-recheck1 | SPL-20 | recheck | opus-medium | briefs/spl20-recheck1.md | ship |
| spl18-tests | SPL-18 polish | tests first | opus-high | briefs/spl18-tests.md | done; 11 red; dup error not reproduced |
| spl18-code | SPL-18 | code | sol-high | briefs/spl18-code.md | done; gates pass; find count max 214 ms |
| spl18-review | SPL-18 | review | opus-high | briefs/spl18-review.md | fix: P1 chart draft erased + 7 P2 |
| spl18-fix1 | SPL-18 | P1 + P2s | sol-high | briefs/spl18-fix1.md | done; gates pass; count max 42 ms |
| spl18-recheck1 | SPL-18 | recheck | opus-high | briefs/spl18-recheck1.md | ship; 2 optional P2 (L82) |
| spl22-analysis | SPL-22 dedupe width | analysis + plan | opus-max | briefs/spl22-analysis.md | done; plan T1-T4, 4 questions (L85) |
| spl22-t1-tests | SPL-22 T1 macros | tests first | opus-medium | briefs/spl22-t1-tests.md | done; route+perf+parity red |
| spl22-t1-code | SPL-22 T1 | code | sol-high | briefs/spl22-t1-code.md | done; 52-col 88-102 ms (was 2.9-3.6 s); 605 core |
| spl22-t1-review | SPL-22 T1 | review | opus-high | briefs/spl22-t1-review.md | ship; 3 P2 (L88) |
| spl22-t2-tests | SPL-22 T2 cell edits | tests first + harness | opus-medium | briefs/spl22-t2-tests.md | done; red as planned; harness median-of-7 interleaved |
| spl22-t2-code | SPL-22 T2 | code | sol-high | briefs/spl22-t2-code.md | done; edit 52-col 90-140 ms (was 2.9 s); 615 core, pytest Py142/Rust125 |
| spl22-t2-review | SPL-22 T2 | review | opus-max | briefs/spl22-t2-review.md | ship; 4 P2 (L90) |
| spl22-t2-fix | SPL-22 T2 | review fixes | sol-medium | briefs/spl22-t2-fix.md | done; P2-1/2/4 red-green, gates pass |
| spl22-t2-recheck | SPL-22 T2 | recheck | opus-high | briefs/spl22-t2-recheck.md | fix; P1-1 aliased star (L91) |
| spl22-t2-fix2 | SPL-22 T2 | P1-1 fix | sol-medium | briefs/spl22-t2-fix2.md | done; alias guard red-green |
| spl22-t2-recheck2 | SPL-22 T2 | recheck 2 | opus-high | briefs/spl22-t2-recheck2.md | ship |
| spl22-t3-tests | SPL-22 T3 threshold | tests first | haiku-high | briefs/spl22-t3-tests.md | done; 6 red (NULL width 3.09x) |
| spl22-t3-code | SPL-22 T3 | code | sol-medium | briefs/spl22-t3-code.md | done; NULL 3.15x->1.32x; core pass |
| spl22-t3-review | SPL-22 T3 | review | opus-medium | briefs/spl22-t3-review.md | ship; 3 P2 (L94) |
| spl22-t4-tests | SPL-22 T4 null fractions | measure + tests first | opus-medium | briefs/spl22-t4-tests.md | done; sku still 2.0-2.3x -> T4 needed; red tests |
| spl22-t4-code | SPL-22 T4 | code | sol-high | briefs/spl22-t4-code.md | done; sku 1.17x, 639 core, pytest both, browser check |
| spl22-t4-review | SPL-22 T4 | review | opus-high | briefs/spl22-t4-review.md | fix; P1-1 stale merge + 5 P2 (L97) |
| spl22-t4-fix | SPL-22 T4 | review fixes | sol-high | briefs/spl22-t4-fix.md | done; all 5 fixed, grp 78/102 ms, sku 86/105 ms |
| spl22-t4-recheck | SPL-22 T4 | recheck | opus-high | briefs/spl22-t4-recheck.md | ship; 2 P2 (L98) |
| spl22-t4b-tests | SPL-22 T4b prefetch | tests first | opus-medium | briefs/spl22-t4b-tests.md | done; 2 new browser tests red, file green-able on WebKit |
| spl22-t4b-code | SPL-22 T4b | code | sol-medium | briefs/spl22-t4b-code.md | done; WebKit 6/6, CI 58 |
| spl22-t4b-review | SPL-22 T4b | review | opus-medium | briefs/spl22-t4b-review.md | fix; P1 skip passes, P2 unpinned step (L99) |
| spl22-t4b-fix | SPL-22 T4b | review fixes | sol-medium | briefs/spl22-t4b-fix.md | done; TAP guard + step pin |
| spl22-t4b-recheck | SPL-22 T4b | recheck | opus-medium | briefs/spl22-t4b-recheck.md | fix; P1-2 zero-test file passes (L100) |
| spl22-t4b-fix2 | SPL-22 T4b | P1-2 fix | sol-low | briefs/spl22-t4b-fix2.md | done; 4 negatives rejected |
| spl22-t4b-recheck2 | SPL-22 T4b | recheck 2 | opus-medium | briefs/spl22-t4b-recheck2.md | ship |
| spl24-analysis | SPL-24 | analysis + plan | opus-max | briefs/spl24-analysis.md | done; all caps pass here, 10 tasks, Q1-Q6 (L105) |
| spl24-t1-tests | SPL-24 T1 | red tests | opus-medium | briefs/spl24-t1-tests.md | done; 3 red + 1 guard, width guard 9 |
| spl24-t1-code | SPL-24 T1 | code | sol-high | briefs/spl24-t1-code.md | done; 52-col sorted page 102 -> 7 ms debug |
| spl24-t1-review | SPL-24 T1 | review | opus-high | briefs/spl24-t1-review.md | fix; 3 P2 + P3, no P1 (L106) |
| spl24-t1-fix | SPL-24 T1 | review fixes | sol-medium | briefs/spl24-t1-fix.md | done; both mutations red |
| spl24-t1-recheck | SPL-24 T1 | recheck | opus-medium | briefs/spl24-t1-recheck.md | ship |
| spl24-t2-tests | SPL-24 T2 | red tests | opus-medium | briefs/spl24-t2-tests.md | done; 3 red + 2 guards, width guard 10 |
| spl24-t2-code | SPL-24 T2 | code | sol-high | briefs/spl24-t2-code.md | done; deep page 394 -> 7 ms debug |
| spl24-t2-review | SPL-24 T2 | review | opus-high | briefs/spl24-t2-review.md | fix; P1 numbered display SQL (L107) |
| spl24-t2-fix | SPL-24 T2 | review fix | sol-medium | briefs/spl24-t2-fix.md | done; plain display restored, mutation red |
| spl24-t2-recheck | SPL-24 T2 | recheck | opus-medium | briefs/spl24-t2-recheck.md | ship; P3 builder.rs at cap (L108) |
| spl24-t3-tests | SPL-24 T3 | red tests | opus-medium | briefs/spl24-t3-tests.md | done; 2 red route + 2 red caps + 3 guards |
| spl24-t3-code | SPL-24 T3 | code | sol-medium | briefs/spl24-t3-code.md | done; stats 99.8 -> 63.5, box 61.9 -> 46.1 ms perf |
| spl24-t3-review | SPL-24 T3 | review | opus-medium | briefs/spl24-t3-review.md | ship; P3 fixture types only |
| spl24-t4-tests | SPL-24 T4 | red tests | opus-medium | briefs/spl24-t4-tests.md | done; size check vs level 3/6 refs red (544,103 = level 6); perf 5.43 s red, 3.58 s with patch |
| spl24-t4-code | SPL-24 T4 | code | sol-medium | briefs/spl24-t4-code.md | done; 5.43 -> 3.93 s, 82.8 -> 92.6 MB |
| spl24-t4-review | SPL-24 T4 | review | opus-medium | briefs/spl24-t4-review.md | ship; 2 P3 no change |
| spl24-t5-tests | SPL-24 T5 | red tests | opus-medium | briefs/spl24-t5-tests.md | done; 2 red route + 2 red caps + guards; 4,096-col CI 3.9 s |
| spl24-t5-code | SPL-24 T5 | code | sol-high | briefs/spl24-t5-code.md | done; confirm 1.82 -> 1.51 s, 4096 cols 3.75 -> 1.64 s |
| spl24-t5-review | SPL-24 T5 | review | opus-high | briefs/spl24-t5-review.md | ship; differential identical over 5,053 cols |
| spl24-t6-tests | SPL-24 T6 | tests | opus-medium | briefs/spl24-t6-tests.md | done; 31 parity cases identical, cap red 2425 ms |
| spl24-t6-code | SPL-24 T6 | code | sol-high | briefs/spl24-t6-code.md | done; CSV 2425 -> 1421 ms |
| spl24-t6-review | SPL-24 T6 | review | opus-high | briefs/spl24-t6-review.md | ship w/ P2-1 test gap + 4 P3 (L112) |
| spl24-t6-fix | SPL-24 T6 | review fixes | sol-medium | briefs/spl24-t6-fix.md | done; M3 red in crate + parity |
| spl24-t6-recheck | SPL-24 T6 | recheck | opus-medium | briefs/spl24-t6-recheck.md | ship |
| spl24-t7-tests | SPL-24 T7 | red tests | opus-medium | briefs/spl24-t7-tests.md | done; 4 red, delete never finds xlsx cache |
| spl24-t7-code | SPL-24 T7 | code | sol-medium | briefs/spl24-t7-code.md | done; full suite pass |
| spl24-t7-review | SPL-24 T7 | review | opus-medium | briefs/spl24-t7-review.md | ship; 3 P3 noted |
| spl24-t8-tests | SPL-24 T8 | red tests | opus-medium | briefs/spl24-t8-tests.md | done; 3 red, width cap 16,384 today |
| spl24-t8-code | SPL-24 T8 | code | sol-medium | briefs/spl24-t8-code.md | done; serial suite pass, 2 timing flakes noted (L116) |
| spl24-t8-review | SPL-24 T8 | review | opus-medium | briefs/spl24-t8-review.md | ship; 3 P3 deferred |
| spl24-t9-tests | SPL-24 T9 | tests + measure | opus-medium | briefs/spl24-t9-tests.md | done; all green, covered by T1+T2 |
| spl24-t9-review | SPL-24 T9 | review | opus-medium | briefs/spl24-t9-review.md | ship; both mutants red |
| spl24-t10-tests | SPL-24 T10 | red tests | opus-medium | briefs/spl24-t10-tests.md | done; 2 red + pins; FOUND pre-existing SEC-5 breach (L120) |
| spl24-t10a-tests | SPL-24 T10a | red tests | opus-medium | briefs/spl24-t10a-tests.md | done; 4 red (flat node, workspaces, join), 2 legit-writer pins |
| spl24-t10a-code | SPL-24 T10a | code | opus-high | briefs/spl24-t10a-code.md | done; seal (read-only) + per-engine hard link; 4 red green; 1 assertion changed (allow list), needs ruling |
| spl24-t10a-review | SPL-24 T10a | security review | opus-max | briefs/spl24-t10a-review.md | fix; seal holds; P1-1 Windows test, P2-1/2 pins; PRE-1/2 found (L123) |
| spl24-t10a-fix | SPL-24 T10a | review fixes | opus-high | briefs/spl24-t10a-fix.md | done; both mutants red |
| spl24-t10a-recheck | SPL-24 T10a | security recheck | opus-high | briefs/spl24-t10a-recheck.md | ship; R-1 P3 to T10b |
| spl24-t10b-tests | SPL-24 T10b | red tests | opus-medium | briefs/spl24-t10b-tests.md | done; 8 red (5 breach, R-1, 2 seal) |
| spl24-t10b-code | SPL-24 T10b | code | opus-high | briefs/spl24-t10b-code.md | done; 8 green + link seal test; only T10 reds left |
| spl24-ci-fix | SPL-24 | CI fix (test cfg/ignore) | opus-low | briefs/spl24-ci-fix.md | done; host+linux clippy clean |
| spl24-t10b-review | SPL-24 T10b | security review | opus-max | briefs/spl24-t10b-review.md | ship; P2-1 cross-volume ruling, 5 P3 (L126) |
| spl24-t10b-fix | SPL-24 T10b | review fixes | opus-high | briefs/spl24-t10b-fix.md | done; 5 tests, 5 mutants red, RAM-disk cross-volume pass |
| spl24-t10b-recheck | SPL-24 T10b | security recheck | opus-high | briefs/spl24-t10b-recheck.md | ship; R-1 + N-2 fixed in L128 |
| spl24-t8-timing | SPL-24 T8 | relative timing bound | opus-low | briefs/spl24-t8-timing.md | done; gate passed |
| spl24-t10b-final | SPL-24 T10b | R-1 + N-2 | opus-medium | briefs/spl24-t10b-final.md | done; mutants red, full core green |
| spl24-t10-code | SPL-24 T10 | code | opus-high | briefs/spl24-t10-code.md | done; 18.5 → 0.8 MB/node |
| spl24-t10-review | SPL-24 T10 | security review | opus-max | briefs/spl24-t10-review.md | ship; 2 P2 rulings, 3 P3 (L131) |
| spl24-t10-fix | SPL-24 T10 | review fixes | opus-medium | briefs/spl24-t10-fix.md | done; 704/0 |
| spl24-t10-recheck | SPL-24 T10 | recheck | opus-high | briefs/spl24-t10-recheck.md | ship; P2-A 0.45 ms/call (L132) |
| spl24-t10-p2a | SPL-24 T10 | P2-A Rust-side marker check | opus-medium | briefs/spl24-t10-p2a.md | done; 0.98 → 0.34 ms |
| spl24-t10-p2a-recheck | SPL-24 T10 | P2-A recheck | opus-medium | briefs/spl24-t10-p2a-recheck.md | ship |
| spl24-t8-diagnose | SPL-24 T8 | diagnose CI refusal cost | opus-high | briefs/spl24-t8-diagnose.md | done; IMPORTING lock wait, test-only fix |
| spl24-winunlink | opus-low | Windows pytest: clear read-only bit before unlinking sealed upload (test-only, run 48993976360) | done eca000d, killed |
