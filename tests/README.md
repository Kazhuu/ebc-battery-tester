# Physical-authority boundary regressions

All fixtures are software-only; they must not open a real tester. CI runs them on
every PR alongside the ordinary Rust tests and native container smoke jobs.

The [normative physical-authority contract](../docs/physical-authority-model.md)
defines the permanent [acceptance-test families](../docs/physical-authority-model.md#17-minimum-permanent-acceptance-test-families)
and [physical-control PR checklist](../docs/physical-authority-model.md#18-physical-control-pr-checklist).
The suites below provide software boundary evidence, not proof that physical
hardware obeyed a command; documentation-only changes need no repeated battery test.

## Production server

```sh
cargo build --locked --no-default-features --features server --bin ebc-server
python tests/physical_authority.py target/debug/ebc-server "$(mktemp -d)/pty"
```

This starts the actual server against Linux PTYs and uses real HTTP commands and
parsed protocol reports. It checks unknown/stale safety Stop, all CC/CP/CV mode
contradictions (manual/cycle, first Active/Running, ordinary/firmware), and fresh
contradictory observations lasting longer than a TimerSync interval. Wire bytes,
history, metrics, conservative state, and explicit recovery are asserted. It also
checks fragmented Start/Stop/expiry/reconnect boundaries, finite acquisition,
firmware closing/classification, receive-prefix contradictions, reserved manual
and saved-recipe controls, Rest current violations, all directed contradictory
terminal modes, owned Continue segments in persisted CSV, and Disconnect despite
an actual `/dev/full` telemetry flush failure. Artifacts
are written only to the supplied new directory; failures preserve them.

Native direct Rust tests in `src/usb_native.rs` also run the production
command queue and receive loop as well as authorization/write/completion against
software PTY pairs. A PTY write-return hook tests real contradictory input arriving
during Adjust/calibration before semantic completion. Shared local tests
exercise receipt-age equality, parsed firmware sampling, and connection generations.

## Browser WebUSB worker

```sh
scratch="$(mktemp -d)"
python tests/webusb/prepare.py "$scratch/source"
(cd "$scratch/source" && EBC_WASM_DEFAULT_TRANSPORT=remote trunk build --locked --dist "$scratch/dist")
npm ci --prefix tests/webusb
export CHROME_PATH="${CHROME_PATH:-$(command -v chromium)}"
node tests/webusb/run.mjs "$scratch/dist"
```

The preparation script copies source and appends a visibility-only adapter to the
scratch copy. Production parser, worker, controller, cycle and USB transfer checks
remain unchanged. No adapter is shipped in normal builds. The JavaScript USB fixture
controls the actual `transferIn`/`transferOut` Promises, including full/short/stalled
success and rejection. A controlled monotonic browser clock tests exact age equality
and long schedules without wall-clock sleeps. Coverage includes queued ordinary and
firmware reports, multiple frames, pre-command acknowledgements, settling-zero,
generation replacement, tab resumption, Start/Resume/Adjust/calibration rejection,
Stop retries/deduplication, and sustained mode contradictions. Conformance cases
also cover oldest-byte fragments, acquisition equality, firmware closing, Rest
contradictions, owned Continue segments, four-reference calibration, reserved
entry points, never-settling output/open/close, resource retirement, and late
completions. A separate wall-clock discontinuity veto exercises host clocks that
exclude suspension; wall time never grants observation freshness. Captures retain
the last published state without manufacturing a new event when nothing changed.
If Chromium is installed under another name, set `CHROME_PATH` to its executable.
`probe.mjs` can also run through Browserless using its `{page, context}` entry point.
Set `context.url` to the served test build URL reachable from that browser and
`context.section` to `queue`, `modes`, `conformance`, or `cv-timeout`.

## CV timeout scenarios only

After preparing the server and browser builds above, run from the source repository:

```sh
cargo test --all-features native_charge_timeout -- --ignored
python tests/physical_authority.py target/debug/ebc-server "$(mktemp -d)/cv-timeout-pty" cv-timeout
node tests/webusb/run.mjs "$scratch/dist" cv-timeout
```

Use a new PTY scratch path and the actual Chromium and scratch distribution paths.
Both full suites also include these cases. Each enables one CV timeout at one minute
and disables the other with zero. Fresh 4,000 mV Active reports stay below the
charging case's target and reach the absorption case's target. The fixtures check
the Stop frame, then require CV Idle with retained current to hold the recipe in
Settling until a later zero-current report allows CC Start. The PTY cases run in
parallel for about one minute; WebUSB uses the controlled clock. The separate
native PTY test takes a real minute and checks that a manual absorption cutoff
writes Stop instead of TimerSync and requires inactive confirmation.
