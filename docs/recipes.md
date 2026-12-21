# Recipes and automated cycles

A recipe is an ordered list of **CC discharge**, **CP discharge**, **CV charge**
and **Rest** steps. **Repeat whole recipe** sets how many times the entire list runs.
Each execution records its own copy of the steps.

## Quick examples

Try these in [mock mode](server.md#mock-mode) with the simulated tester connected.
Before using physical hardware, check every setting against the cell's specifications.

- **One-minute rest:** In **Cycle / Recipe**, set the only step to **Rest**,
  enter `60` seconds and set **Repeat whole recipe** to `1`. Choose **Start draft**.
  Use **Stop recipe** to cancel the cycle.
- **Discharge and rest:** Set step 1 to **CC discharge** with `500` mA current,
  `3000` mV cutoff voltage and `0` minutes cutoff time. Choose **Add step** and
  set step 2 to **Rest** for `60` seconds. Set the repeat count to `1`.
  Enter a **Recipe name** and choose **Save as new** under **Saved recipes**.
  Select the saved recipe, optionally name this execution, and choose
  **Start saved recipe**. On a remote server, open [History](history.md) to
  inspect the cycle and its discharge run.

After a device step finishes, the controller waits for a later compatible
inactive report with zero current before advancing. Keep the controlling
backend running throughout the cycle.

## Saved recipes and execution snapshots

Saved recipes are reusable editable templates with immutable installation-local
IDs, required names, and optimistic-concurrency revisions. Names need not be
unique. A new recipe starts at revision 1; updating its name or complete flat
`CycleRecipe` requires the current `expected_revision` and increments the
revision once. Stale updates and deletes return `409 Conflict`.

A cycle started by saved recipe ID atomically captures the template's current
complete `CycleRecipe` and an immutable `{id, name, revision}` reference. The
execution engine uses only that snapshot and never reads the template again.
Editing or deleting a saved recipe never changes an already-started execution.
The optional execution name remains independent from the required recipe name.
Ad-hoc `/api/cycle/start` executions have no saved-recipe provenance.

Remote clients share the server library persisted under
`/data/recipes/<recipe-id>.json`. Local USB/WebUSB libraries instead remain in
the existing eframe application storage. Local and remote libraries are never
merged automatically.

## Portable recipe files

Use **Export selected** to share a template and **Import recipe** to add it to another library.

Portable recipe files are ordinary single-recipe JSON with the recommended
`.ebc-recipe.json` suffix. Saved recipe IDs and revisions are local to one
installation. Portable files contain no installation-specific identity. Import
always creates a new saved recipe with a fresh ID, revision 1, and new local
timestamps, even when the name or contents duplicate an existing recipe.

Version 1 uses the existing flat recipe language:

```json
{
  "format": "ebc-battery-tester-recipe",
  "version": 1,
  "name": "4.2 V capacity test",
  "recipe": {
    "steps": [
      {
        "type": "device",
        "config": {
          "mode": "discharge_constant_current",
          "current_ma": 500,
          "cutoff_voltage_mv": 3000,
          "cutoff_time_min": 0
        },
        "completion": "hardware"
      },
      {
        "type": "rest",
        "duration_seconds": 60
      }
    ],
    "repeat_count": 1
  }
}
```

## Charging timeouts

Manual constant-voltage charges and individual CV recipe steps accept two
optional limits. Both use whole minutes (0–999). Zero or omission disables
that limit, including for existing saved recipes.

| Control | JSON field | Starts when |
| --- | --- | --- |
| Charging timeout | `charging_timeout_min` | The tester first confirms active charging. Includes absorption. |
| Absorption timeout | `absorption_timeout_min` | An active report first measures at least the target voltage. Voltage dips do not reset it. |

For example, `840` and `120` limit charging to 14 hours including at most
2 hours of absorption. Reaching target at hour 9 gives a cutoff at hour 11;
reaching it at hour 13 gives a cutoff at hour 14. The device's current cutoff
can finish the charge sooner. Each new charge starts with fresh timers.
Within the same session, Continue preserves elapsed charging time and, for
the same target, elapsed absorption time. Paused time does not count.
The server resumes its recorded settings; edits to a remote draft apply to
the next Start.

The backend sends Stop at the first elapsed limit. The run result identifies
the timeout after the tester confirms inactivity. The recipe waits for a
subsequent compatible zero-current inactive report before advancing. A timed
completion does **not** establish full charge. Explicit Stop cancels the cycle.

**These are software limits.** Keep the controlling backend running and
receiving reports. Loss of communication, suspension or a failed write can
leave the tester charging. Neither timer is programmed into the tester.
Closing a remote UI leaves the server running; closing a direct WebUSB tab
removes the executor.

Upgrade the server and all clients before enabling these fields. Older strict
decoders can reject timed recipes, history or snapshots. Disabled fields are
omitted from JSON to preserve the original format.

See the [API reference](api.md) for start requests and recipe endpoints.
