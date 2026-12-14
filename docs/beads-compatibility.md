# Beads CLI qualification through 1.4.0

Tested 2026-12-14 and 2026-12-15 on Linux x86-64 with separate fresh embedded databases. Each
archive came from the corresponding official GitHub release and passed SHA-256
verification against its release checksums before extraction. No installed
binary or real database was used. These results concern btui compatibility.
**A database migrated to 1.4.0 cannot be downgraded.** See the
[1.4.0 operator instructions](https://github.com/gastownhall/beads/releases/tag/v1.4.0)
before changing any installation. Back up with the matching old tools outside
the store, coordinate all clients and writers, and leave migration to the
owner. Never rely on an older client refusing an upgraded database.

| Release | Binary revision | Linux amd64 archive SHA-256 | Journal |
| --- | --- | --- | --- |
| [1.2.2](https://github.com/gastownhall/beads/releases/tag/v1.2.2) | 6c124203e | `8140098a51d3b81d5548d1c5e6db1a2d9930e5d141efe2a4bff7d079c4d321e8` | Unsupported |
| [1.3.0](https://github.com/gastownhall/beads/releases/tag/v1.3.0) | f45b249ce | `2f92b904ecf35b607e44dc5c39229173af69c54f1183e8d709f1773540cdcf3b` | Off and on |
| [1.3.4](https://github.com/gastownhall/beads/releases/tag/v1.3.4) | 7ef2fd05e | `175c26904bde3ff9168d2282ff6b56f17b17f60c22fa5acb3dacc9fb3465303a` | Off and on |
| [1.4.0](https://github.com/gastownhall/beads/releases/tag/v1.4.0) | 98652e20e | `aa15ed0645ad56ccccfb152d636c88877a3b8715c5c0c4a517da72dab0b81c5d` | Off and on |

## Standalone and proxied-server

On 2026-12-14 and 2026-12-15 the [server PTY harness](../scripts/qualify-server) exercised
the same Linux amd64 bd archives against fresh instances of
[Dolt 2.6.0](https://github.com/dolthub/dolt/releases/tag/v2.6.0).
The official `dolt-linux-amd64.tar.gz` matched the GitHub release asset SHA-256
`a8d4c2e2e94b85fd3592cb80748044f846ccfd03d25a536ed1f754baf7da6401`.
Dolt was external in both modes. Each row used a fresh instance per mode
and journal setting.

| bd | Journal requested | Standalone | Experimental proxy |
| --- | --- | --- | --- |
| 1.2.2 | Unavailable | Passed | Init reports unimplemented |
| 1.3.0 | Off and on | Passed | Strict reads refused |
| 1.3.4 | Off and on | Passed | Strict reads refused |
| 1.4.0 | Off and on | Passed | Strict reads refused |

Standalone matched embedded behavior on the tested paths. Active listed two
issues, ready listed only the prerequisite and enriched detail linked both
directions. An external comment appeared in open detail. Removing the
dependency cleared the link and made both issues ready. Journal-on runs
checked a live follower and comment, dep_add and dep_remove records.
Journal-off runs had no records on journal-capable releases. Revision polling
remained enabled, so refresh timing alone cannot identify the trigger.
Stopping Dolt and pressing `r` surfaced an unreachable server. Restarting
against the same data, changing a title and pressing `r` showed the new title.
A second title update tested automatic recovery. A preliminary 1.3.4 run timed out during event-only recovery with an
unexpected EOF from the SQL follower. The revised journal-on checks require
the disconnected follower to exit before restarting Dolt. The harness
then waits for a new follower, lets replay settle and uses
`--dolt-auto-commit off` for that write. It requires an unchanged revision
and a visible update within seven seconds, clear of the 30-second refresh.
For an outage, ask the owner to restore the configured service and retry.

Observed milliseconds from writer exit to PTY detection in one release-build
run per standalone case. Cases ran concurrently. The final column measures
the second update after recovery, excluding follower restart time.

| bd | Journal | Comment | Dependency removed | Automatic update after recovery |
| --- | --- | ---: | ---: | ---: |
| 1.2.2 | off | 1527 | 2075 | 401 |
| 1.3.0 | off | 1573 | 2039 | 829 |
| 1.3.0 | on | 1064 | 745 | 1100 |
| 1.3.4 | off | 1556 | 1850 | 784 |
| 1.3.4 | on | 1352 | 1536 | 1259 |
| 1.4.0 | off | 1853 | 1692 | 297 |
| 1.4.0 | on | 1286 | 1162 | 1057 |

The proxy runs initialized real external-backed proxies and seeded issues
through bd. A fixture writer added a comment to the original issue after
restart and a fresh SQL connection appeared in the server log. With either
journal setting, `--readonly` list, list --ready,
ready and enriched show failed with `proxy.readonly.unsupported`. Revision
status returned `proxy.vc.unsupported`. btui displayed the read-only limit
even across a server stop, restart and retries. A retained error may require
no new terminal output. The original check for repeated error text timed
out on retries. The revised wrapper matches each new list process to its own
nonzero exit and structured non-mutating refusal. The PTY must enter and
leave the refreshing state and still show the refusal. The refusal precedes browsing,
so navigation, refresh, journal delivery and useful recovery cannot be
qualified there. Ask the owner for a compatible standalone or embedded
workspace. Keep `--readonly` in place. No transport change, store conversion
or migration is part of this test. Managed children, shared servers, remote
hosts, TLS, HTTP and other version pairs remain untested.

Use private absolute binary paths after verifying the archives above, with
Git, Python 3 and pyte on Linux. For example, run each mode separately.

```bash
"$PYTHON" scripts/qualify-server "$BTUI_BINARY" "$BD_BINARY" "$DOLT_BINARY" 1.4.0 server on
"$PYTHON" scripts/qualify-server "$BTUI_BINARY" "$BD_BINARY" "$DOLT_BINARY" 1.4.0 proxy off
```

The harness starts from an empty HOME and an allowlisted environment.
It provisions a random password offline, skips default root creation, binds
Dolt to an ephemeral IPv4 loopback port and lets bd allocate the proxy port.
Only fixture setup and synthetic writers may issue writable commands.
The PTY wrapper requires read-only JSON. On quit the harness checks terminal
restoration and follower exit, allowing up to two seconds for in-flight
one-shot reads to finish. Three earlier follow-up cases needed this allowance.
The final 13 server PTY runs reported no pending reads at exit.
The 1.2.2 proxy case ended at initialization.
The harness shuts down Dolt, reaps detached children as a
Linux subreaper and removes the private directory. Caller-supplied binaries
remain the caller's responsibility.

## Command contracts

The [capture harness](../scripts/qualify-bd) passed with default JSON output
on every row. It checks all nine view/sort combinations, empty results, enriched
show in root, nested and linked worktrees, revision status, unknown IDs and
read-only refusal. The synthetic writer also exercised the handoff commands
`bd prime`, `bd show ID`, `bd update ID --claim`, label update, close and reopen.
Each journal-capable release produced all seven operations, including dependency
changes and comments, and initial and midstream pruning errors. Rust tests
replay [1.3.4](../tests/fixtures/bd-1.3.4-json-unset.json) and
[1.4.0](../tests/fixtures/bd-1.4.0-json-unset.json) alongside
[earlier captures and envelope modes](beads-1.3-migration.md#json-envelope-qualification).
They compare the actual adapter arguments, IDs in wire order, counts, both
relationship directions, comments, diagnostic handling and event framing.
Explicit envelope modes on the newer releases were not part of this run.

A separate synthetic v66 workspace made by 1.3.4 produced a
[1.4.0 read-only refusal](../tests/fixtures/bd-1.4.0-schema-refusal.json)
with exit 1 and empty stdout. The paired 1.3.4 binary could still list it.
No migration or skew override was used.

## Follow-up regression checks

The comparison below uses the release baseline. A separate set of negative
controls used the original integration tree `28f93b6c81b59318bcc30ec55fd8c94e6cc526e8`.

- With only the new Rust tests and test helpers applied, that tree allowed a
  browser launch after a cached closed relationship, reused an open cache entry
  despite a newer deferred list row and timed out during mixed journal batches
  and revision changes. All three tests pass on the candidate. The first
  also checks deferred and explicitly blocked relationships.
- With 1.4.0 and journaling off, the original integration debug build retained
  the injected version failure after `r`. The candidate release build refused
  work during the error and recovered after one retry. The journal-off
  feature checks reproduced this recovery on all four releases.
- The original integration harness rejected migration sentinels inherited
  from f8126c0 before its first list. The updated harness exercises that
  baseline separately. A deliberate attempt to use the candidate as the
  baseline failed on its version probe.

Further Rust tests cover a fresh relationship veto against a cached open
issue both inside and outside the current list, and a list veto while detail
is open with an unchanged timestamp. A rendered terminal test applies a
filter rejected by the source, visits detail, and checks that the browser
still labels the retained rows with the last successful query and reports
the failure.

The tests also cover browser return without following a prefetched issue,
vetoes from dependency-tree replies, and retained filters beside an available
release notice, including long filter lists at 28, 48 and 80 columns.
A filtered-list regression drops an explicitly blocked issue after an
unrelated journal update and verifies fresh enrichment on navigation.
A failed show no longer prevents a launch from a different valid cache
entry. Raw and enveloped positional flag arrays fail closed.
A mismatched or ambiguous show response is rejected.

Rendered tests cover an incompatible Ready view opening the filter editor
without a work retry, plus compact executor labels and clickable controls
at 120 and 140 columns. Local status search excludes newly blocked rows
after both foreground and cached relationship navigation. Equal-timestamp
list tests cover a cached blocked row changing to open or deferred.
A timer-driven test preserves a history comparison and a collapsed return
tree on an unchanged list, rechecks eligibility and invalidates the tree
when the next list changes. Navigation tests follow a link from Why to
another blocked ID with a stale negative flag and revisit a cached parent
after its formerly blocked child is confirmed open. Controlled reply ordering
covers late direct and linked prefetch vetoes and diagnostic return while
the restored parent's show is delayed, fails or is superseded. History tests
distinguish newlines from literal escapes and empty values from em dashes.
A controlled invalidated show allows navigation by ID without applying
the stale linked status, even on cancellation.

The 1.2.2 feature wrapper extended a real tree response with synthetic
padding and moved the ready issue beyond row 500 with a blocked status.
The tree displayed its truncation marker. Both browser launch keys
reported the veto with the ready result intact and the fixture untouched.
The adapter tests also cover statuses behind depth and cycle cutoffs.
Journal-off feature runs check that a failed filter probe offers no
ineffective reload key.

The 1.4.0 journal-on feature run also tested both `w` and `W` from an
already open issue. For this check only, the fixture wrapper changed its
stored status to blocked in list and show output, preserving timestamps
and leaving the real negative dependency flag intact. An unrelated journal
write requested a refresh. Both launch keys reported the stored veto, and
the executor fixture remained untouched.

A startup race can cause a refresh-in-progress refusal before the feature
test sees the specific dependency refusal. This occurred during earlier
1.4.0 and 1.3.0 journal-on runs and the first 1.3.4 journal-on attempt
on the measured build.
Fresh fixtures were used to verify the unchanged assertions.

## Terminal and performance results

The [PTY harness](../scripts/qualify-pty) used Git blob
`817089bcb4fee5d971660b0b39457878d698a26c` for both f8126c0 and the candidate.
The two builds ran on a shared host.
A preliminary 1.3.4 journal-off run failed its quit check. The harness
now samples exit before checking the wait condition so normal exit
between polls cannot cause a false failure. A preliminary 1.3.0 run
observed a live events process with journaling off. The monitor retries
disabled journals every 30 seconds. The harness allows up to three
seconds for an in-flight probe to exit and still checks for no watcher
at handoff. The paired measurements below use the revised checks.

Each pair gives the `f8126c0` release build with `--baseline` followed by
the candidate release build with default checks. Both used the same pinned
bd and journal setting in independent workspaces. Journal-off rows
measure the polling path. The earlier build
already used event invalidation when enabled. Each cell represents one run per
build on a shared host with concurrent tests. Timing includes PTY processing
and a logging wrapper. Host load varied between runs.

| bd | Journal | Idle revision calls | Burst lists | Burst revision calls | Final title ms | Slower key ms | Comment ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1.2.2 | unavailable | 3/3 | 2/2 | 2/2 | 1258/2314 | 17/13 | 1731/2608 |
| 1.3.0 | off | 3/3 | 1/1 | 1/2 | 254/1166 | 9/21 | 1175/2028 |
| 1.3.0 | on | 4/3 | 3/4 | 1/2 | 258/63 | 7/16 | 1057/1069 |
| 1.3.4 | off | 4/3 | 2/1 | 2/3 | 905/661 | 19/147 | 2081/2910 |
| 1.3.4 | on | 3/4 | 2/1 | 2/2 | 310/1179 | 6/13 | 1070/2699 |
| 1.4.0 | off | 3/4 | 2/2 | 2/2 | 661/62 | 9/16 | 2222/3434 |
| 1.4.0 | on | 3/3 | 4/4 | 3/3 | 260/520 | 20/66 | 1267/1988 |

The eight-second idle sample followed a two-second settling delay. Only
revision calls appeared in those samples among the four measured commands.
Eight sequential external title writes caused no shows or follower starts
during the browser burst. Title latency starts at
observed completion of the last writer. Key latency is the slower of two selection
changes during the first write. Comment latency measures an external comment
appearing in open detail. The counts cover list, show, revision and events commands.
They exclude the candidate version and eligibility reads. The measurements
do not establish an overall performance gain. CPU and memory overhead were not profiled.

All fourteen runs used a 140×42 controlling PTY, navigated selection and both
relationship directions, switched active/ready/closed views, checked the final
selected title and comment, handed off to a foreground fixture with the
watcher absent, and picked up a write made during handoff. Terminal attributes,
alternate-screen exit, mouse release and no remaining session processes were
checked. Journal-on runs killed the follower, observed a visible failure and
updated title, and saw replacement in about 30 seconds. The revised monitor
resumed at sequences 16, 17 and 16 for 1.3.0, 1.3.4 and 1.4.0.
The earlier monitor restarted at zero in all three cases.

A separate 1.4.0 recovery run resumed at cursor 16 after 30,108 ms.
With the revision held constant, an event-driven update appeared in
1,816 ms. The same replacement follower remained live and the observation
finished 21,706 ms before the deadline, which reserves one second before
scheduled reconciliation.
Pruning during handoff caused the expiry notice on return, a fresh baseline
and a new follower at head 20. The transient handoff confirmation was dismissed
with a navigation key to read the notice.

In a separate paired 1.4.0 run with detail open, a journaled update to an
unrelated closed issue left the commit unchanged. From the write through five
seconds after list dispatch, baseline/candidate counts were 1/1 lists,
2/2 revision checks and 3/0 shows. A subsequent change to the open
issue with both journal recording and automatic commits suppressed appeared
after 17,047/19,351 ms. The harness compared the journal and commit before
and after this write. This exercises reconciliation without either signal.

### Filesystem sync and clone restart

A separate 1.4.0 PTY run used a writer and a reader in independent embedded
workspaces. The writer pushed to a private temporary `file://` Dolt remote.
The reader bootstrapped with `bd init --remote` and ran btui with the journal
enabled. Before the second push the harness checks the entire prior writer
journal and requires exactly three contiguous new records in order.
The rerun observed sequence 9 updating `qual-blocked`, 10 commenting on
that issue and 11 creating `qual-synced`. The reader still held its earlier
revision and title until an explicit `bd dolt pull`. The pull advanced the
reader revision while its journal stayed empty. The open detail updated without
input, showing the replicated title and comment with both relationship
directions intact. Returning to the list showed the new row, updated count, and
the same selected issue with its new title. The first follow-up attempt exceeded the
25-second isolation window under load. The measured run
met the same deadline and showed the detail 1,224 ms after pull returned.

The reader then ingested two clone-local title changes with automatic commits
disabled, reaching journal sequence 2. After clean exit, the harness moved the
reader aside and cloned the remote again at the same path. A fresh btui process
showed the replicated list and detail and started its follower at cursor zero.
The replacement's first local event had sequence 1 and reached open detail
1,729 ms after the write returned, before periodic reconciliation and
with the replacement revision unchanged. Both exits restored terminal
attributes, released the alternate screen and mouse, and left no PTY session
processes. Fixture Git repositories remained unborn and had no remotes.

### Reproduction and limits

Use a private extraction directory per release. Verify the archive with its
release checksums before extracting. Use Python 3 with pyte (tested 0.8.2)
in a private environment, Git and a release build. Run from this checkout,
passing absolute paths to the harnesses. They launch bd only inside disposable
fixtures. Earlier exploratory runs exposed bd init's automatic Git bootstrap
commit in disposable repositories. All three harnesses use stealth initialization,
skip hook and agent setup and check for unborn Git repositories.

```bash
# Build the baseline from the pinned source in a private directory.
BASE=$(mktemp -d)
git archive f8126c0 Cargo.toml Cargo.lock src | tar -C "$BASE" -xf -
cargo build --release --locked --manifest-path "$BASE/Cargo.toml" --target-dir "$BASE/target"
BASELINE="$BASE/target/release/btui"
cargo build --release --locked
BTUI_BINARY="$PWD/target/release/btui"
./scripts/qualify-bd "$BD_BINARY" 1.4.0 "$NEW_CAPTURE"
"$PYTHON" scripts/qualify-pty "$BASELINE" "$BD_BINARY" 1.4.0 off --baseline
"$PYTHON" scripts/qualify-pty "$BASELINE" "$BD_BINARY" 1.4.0 on --baseline
"$PYTHON" scripts/qualify-pty "$BASELINE" "$BD_BINARY" 1.4.0 on --baseline --selective
"$PYTHON" scripts/qualify-pty "$BTUI_BINARY" "$BD_BINARY" 1.4.0 off --features
"$PYTHON" scripts/qualify-pty "$BTUI_BINARY" "$BD_BINARY" 1.4.0 on --features
"$PYTHON" scripts/qualify-pty "$BTUI_BINARY" "$BD_BINARY" 1.4.0 off
"$PYTHON" scripts/qualify-pty "$BTUI_BINARY" "$BD_BINARY" 1.4.0 on
"$PYTHON" scripts/qualify-pty "$BTUI_BINARY" "$BD_BINARY" 1.4.0 on --recovery
"$PYTHON" scripts/qualify-pty "$BTUI_BINARY" "$BD_BINARY" 1.4.0 on --selective
"$PYTHON" scripts/qualify-pty "$BTUI_BINARY" "$BD_BINARY" 1.4.0 on --sync
```

The PTY uses an allowlisted environment, an isolated home, a logging bd
wrapper and a fixture named codex. Only the candidate btui process receives migration and schema
override sentinels. Both wrappers reject any inherited sentinel. The
`--baseline` mode is exclusively for f8126c0. It omits those sentinels
and the newer dependency messages, rejects candidate version probes and
cannot run feature, recovery or sync checks. Both modes require read-only
JSON calls. Run each standard pair with the matching bd path and version
in the release table, skipping journal-on for 1.2.2. With the journal off,
`--features` fails the first version probe, checks launch refusal, presses
`r` and verifies one retry and reuse of the successful result. Add
`--detail-probe` to the journal-off feature command to retry from issue
detail instead of the browser.
No live executor or desktop was exercised.
These are automated terminal checks. Owner visual acceptance, other platforms,
real managed sessions, network remotes and replacement under a running btui
process remain unverified. See the [separate server runs](#standalone-and-proxied-server)
for externally managed Dolt. Filesystem
replication was exercised only on embedded 1.4.0. The CLI commands used by
btui expose no reliable identity signal for silent store replacement while
running. Restart btui when switching stores. Keep periodic reconciliation
enabled for changes that advance neither the journal nor the revision.

## Pinned upstream comparison

The intervening 1.3.1–1.3.3 releases were source-reviewed only. For each
tag, the release and changelog were cross-checked against the corresponding
`cmd/bd` list, show, vc, output, events, prime, update and close implementations.

| Pinned sources | Effect on btui |
| --- | --- |
| [1.3.1 release](https://github.com/gastownhall/beads/releases/tag/v1.3.1) and [changelog](https://github.com/gastownhall/beads/blob/v1.3.1/CHANGELOG.md) | Ready can include custom active statuses. Delegate it to bd. The explicit active view still selects open, in_progress and blocked. Ephemeral filters and show watch are unused. Partial batch close failure matters to agents checking outcomes. |
| [1.3.2 release](https://github.com/gastownhall/beads/releases/tag/v1.3.2) and [changelog](https://github.com/gastownhall/beads/blob/v1.3.2/CHANGELOG.md) | Historical migration 0059 can leave incorrect blocked flags. This persists even on newer releases. Owners should consult upstream issue 7037 if ready work disappears. btui never recomputes or repairs state. |
| [1.3.3 release](https://github.com/gastownhall/beads/releases/tag/v1.3.3) and [changelog](https://github.com/gastownhall/beads/blob/v1.3.3/CHANGELOG.md) | Project environment allowlisting can emit stderr, notably for GT_ROOT. Successful commands with unexpected diagnostics fail visibly. Failed commands preserve both streams. No routing workaround or stderr suppression. |
| [1.3.4 release](https://github.com/gastownhall/beads/releases/tag/v1.3.4) and [changelog](https://github.com/gastownhall/beads/blob/v1.3.4/CHANGELOG.md) | Restores GT_ROOT handling. No new adapter flags. The default JSON and follower paths passed on a fresh v66 store. |
| [1.4.0 release](https://github.com/gastownhall/beads/releases/tag/v1.4.0) and [changelog including candidates](https://github.com/gastownhall/beads/blob/v1.4.0/CHANGELOG.md) | Schema v74 requires owner consent for existing stores. Full IDs avoid abbreviation notices. Repeated filter changes do not affect the single status selector. Read-only show avoids last-touched updates. Prime may be disabled and claims or closure can fail on external capability dependencies. Stop on migration or a refused claim. |

The [list](https://github.com/gastownhall/beads/blob/v1.4.0/cmd/bd/list.go)
contract still uses unlimited JSON, one view selector, priority or reverse
updated/created sort. [Show](https://github.com/gastownhall/beads/blob/v1.4.0/cmd/bd/show.go)
still needs both enrichment flags. Text comment-tail and brief dependency
options are unused. [Revision](https://github.com/gastownhall/beads/blob/v1.4.0/cmd/bd/vc.go)
uses branch and commit. [JSON output](https://github.com/gastownhall/beads/blob/v1.4.0/cmd/bd/output.go)
remains separate from [event JSONL](https://github.com/gastownhall/beads/blob/v1.4.0/cmd/bd/events.go).
In 1.4.0 even initial follow errors can be compact terminal records.
The optional stdin-EOF flag is omitted for older releases. btui supervises
and reaps the child itself. The [journal](https://github.com/gastownhall/beads/blob/v1.4.0/docs/reference/events-journal.md)
and [record](https://github.com/gastownhall/beads/blob/v1.4.0/internal/eventsjournal/record.go)
provide no bounded success checkpoint bracketing a CLI list. Direct row replay
therefore stays disabled. The handoff leaves [prime](https://github.com/gastownhall/beads/blob/v1.4.0/cmd/bd/prime.go),
[claim and update](https://github.com/gastownhall/beads/blob/v1.4.0/cmd/bd/update.go)
and [close](https://github.com/gastownhall/beads/blob/v1.4.0/cmd/bd/close.go)
to the launched session.
