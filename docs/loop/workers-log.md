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
| spl21-tests | SPL-21 sort ties | tests first | opus-high | briefs/spl21-tests.md | running |
| gate-mid | all | full gate, clean worktree @18cb8f6 | bash | - | PASSED: core lib ok. 461 passed, pytest rust 133/py 149, frontend ok |
