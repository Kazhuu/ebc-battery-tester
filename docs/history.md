# History and exports

The remote GUI's **History** window has **Cycles**, **Manual runs**, and
**Comparison** views,
a case-insensitive name/ID filter (also matching saved-recipe names), and a
manual **Refresh** control. Lists load on demand and remain usable while the
physical tester is disconnected or in error. Server connectivity is required.
Refresh keeps previously loaded lists, details, and comparison curves visible
while new data loads. Loading and failed requests are shown with specific retry
controls; repeated in-flight requests are coalesced.
Manual runs exclude cycle children; children appear inside their parent cycle,
ordered by repeat, step, then immutable run ID. Each child can be opened and
exported independently. Manual and cycle execution names can be edited or
cleared; cycle children remain unnamed and cannot be renamed.

## Plots and comparisons

Run detail shows configuration, result, duration, capacity/energy, device
identity, sample count, and selectable Voltage, Current, or derived Power plots.
Physical plots support Time, Capacity (mAh), or Energy (Wh) on the X axis and
show relevant configuration reference lines. Live physical plots have the same
selectors. Whole-cycle live and history plots support those three metrics with
Time as the only X axis. Cycle detail includes the
complete read-only recipe snapshot, saved-recipe ID/name/revision, whole-cycle
plots, and child summaries. Manual and cycle child physical runs can be added
to a transient comparison of up to four runs. The first selected run is the
baseline and can be reassigned. Comparison curve labels prefer run names and
cycle context, with immutable IDs resolving duplicates. Signed capacity and
energy differences use authoritative archived
`RunSummary` values, including when plotted curves are downsampled. Different
configuration or mode selections show informational warnings. Historical
telemetry has separate transient client
state; browsing never replaces live telemetry or changes physical execution.
Neither server history nor downloaded telemetry is serialized into GUI storage.
Direct/native/WebUSB mode retains live telemetry and explains that persistent
history requires a Remote connection to the server.

## Run and cycle archives

`session.json` stores the current device/test metadata,
including the current run name, and `samples.csv` stores current-run
measurements. Manual runs are archived as soon as a device report confirms
Completed or Stopped, while their current graph and immutable run ID remain
available. Continue resumes that same run; its next terminal report updates the
same archive. Cycle children are archived when the next physical run begins,
and the final child is archived when the cycle completes. Archives live under
`/data/runs/<run-id>.json` and `/data/runs/<run-id>.csv`. Run IDs are sanitized
UTC start timestamps with collision suffixes. `GET /api/runs` lists archived
runs and `GET /api/runs/<run-id>/history.csv` downloads one archive. Current history
remains available from `GET /api/history.csv`.

Cycle executions also retain an independent continuous telemetry stream under
`/data/cycles/<execution-id>.csv`; `/data/cycles/<execution-id>.json` is its
metadata sidecar and stores the execution ID/name, actual recipe snapshot,
optional saved-recipe provenance, start timestamp, and optional state, result,
elapsed milliseconds, and full-resolution sample count. Summary metadata is
written at Start and meaningful state transitions, including terminal states,
not for each device report. Terminal durations remain fixed. Restart recovery
marks nonterminal executions Interrupted with a restart reason and durable
telemetry count; it never resumes them. Saved templates are
stored independently under `/data/recipes/<recipe-id>.json`; no recipe CSVs are
created. The telemetry includes
normal mode reports from device steps, settling, rests, and repeat boundaries
without changing the per-run sample files or metrics. The latest cycle is
exported by `GET /api/cycle/history.csv`; a specific execution is exported by
`GET /api/cycles/<execution-id>/history.csv`.

## History API and compatibility

`GET /api/runs` returns the existing `Vec<RunSummary>` physical-run resource,
including cycle children. `GET /api/runs/{id}` returns
`RunHistory { summary: RunSummary, samples: Vec<Sample> }`.
`GET /api/cycles` returns `Vec<CycleSummary>`; `GET /api/cycles/{id}` returns
`CycleHistory { summary: CycleSummary, samples: Vec<CycleSample>, child_runs: Vec<RunSummary> }`.
Both detail sample arrays use the established 5000-point presentation limit,
including first/last samples and voltage, current, and power bucket extrema.
Raw CSV export retains every
sample and uses `<immutable-id>.csv` filenames (native save dialog or browser
download); server paths are never exposed.

`CycleSummary` has `execution_id: String`, `name: Option<String>`,
`recipe: Option<CycleRecipe>`, `saved_recipe: Option<SavedRecipeReference>`,
`started_at_utc: Option<String>`, `state: Option<CycleState>`,
`result: Option<String>`, `elapsed_milliseconds: Option<u64>`,
`sample_count: usize`, and `child_run_count: usize`. Optional fields deserialize
with defaults. Sidecars add optional/defaulted `state`, `result`,
`elapsed_milliseconds`, and `sample_count`; old files require no migration.
Cycle lists are newest-first by known start timestamp, then execution ID;
unknown timestamps sort last with deterministic ID ordering. Physical run lists
retain their existing descending ID order. Current executing cycles use live
authoritative status and monotonic elapsed time; terminal cycles use saved
elapsed time or the last telemetry sample.

### Legacy files and recovery

Legacy cycle CSV files without a sidecar remain browsable, as do older minimal
sidecars. Counts and fallback elapsed time come from telemetry; unknown recipe,
provenance, start time, and terminal state remain unknown. Malformed metadata,
ID mismatches, and corrupt complete CSV rows produce errors. Reads and renames
do not regenerate telemetry or renumber samples; only the existing repair of
an incomplete final CSV row may modify a file during loading. Lists, detail
loads, renames, comparisons, and exports emit no physical device commands.
History deletion, pagination, and advanced battery-health analysis are outside
this browser.

## Plot limits and full-resolution CSV

The durable CSV retains the complete current run. Initial browser snapshots
are limited to 5000 presentation samples, and the browser remains bounded to
5000 points for the lifetime of the page. Incremental deterministic compaction
keeps the first and latest samples plus voltage/current/power extrema from time
buckets. This affects only browser memory and plotting; raw current and archived
CSV downloads remain complete. Export requests flush and sync the current CSV,
capture its durable byte length, and then stream only that prefix from an
independent file handle. A concurrent sample append therefore cannot extend or
corrupt an in-progress download, and a slow download does not block device
telemetry or commands.

## Energy and capacity

Samples and test status include cumulative `energy_wh`. The server integrates
measured voltage and current with the trapezoidal rule over backend elapsed
time, but never integrates across disconnect, restart, or uncertain-ownership
gaps. The device's two-byte base-240 capacity counter is a raw `u16` value with
a 57,600 mAh modulus. During a confirmed backend-owned run, the server
normalizes plausible high-to-low wraps into a cumulative `u64 capacity_mah` and
ignores stale regressions; it does not infer a wrap across a recovery gap.
`DeviceState.capacity_mah` remains the latest raw hardware counter for
diagnostics, while samples, test status, run summaries, browser live capacity,
and CSV use the normalized cumulative value (divide by 1000 for Ah). Existing
CSV and JSON data without energy fields loads with zero energy.

See [server durability](configuration.md#durability-and-shutdown) and the [API reference](api.md) for related details.
