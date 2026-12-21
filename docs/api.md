# Machine API

## Machine API discovery and compatibility

Remote clients first request `GET /api/info`, without a mutation header. This
version-neutral endpoint returns pre-resolved metadata for the running binary
and persistent installation, even when the tester is disconnected or the device
actor is unavailable. Identity is resolved before HTTP service starts and is
fixed for the process lifetime; discovery makes no actor request or disk read.
It returns `Cache-Control: no-store` so discovery metadata is not retained across
deployments:

```json
{
  "service": "ebc-battery-tester",
  "server_version": "0.6.0",
  "api_version": 1,
  "instance_id": "7f7fb259-89ef-49c2-a545-40ecf8d63e22",
  "capabilities": [
    "cycles.stop",
    "instance.identity",
    "recipes.events",
    "recipes.list",
    "recipes.start",
    "state.status",
    "state.websocket"
  ]
}
```

### Version and installation identity

`service` identifies EBC Battery Tester. `server_version` is the informational
application/package release; clients must **not** use it for feature detection.
`api_version` is the machine API **major compatibility version**, independent of
application releases. `capabilities` is a sorted, unique array of strings for
additive feature discovery.

`instance_id` is the stable UUID of one logical server installation. It follows
`EBC_DATA_DIR` across host, container, URL, and port changes and is independent
of the tester or USB adapter. It is an identifier, not a secret, authentication
credential, authorization token, or proof of trust.

When `instance.identity` is advertised, `instance_id` must be present and contain
the stable installation UUID. This is an additive API-v1 feature: older v1 servers
may omit both the field and capability. Identity-dependent clients should verify
service/API v1, require `instance.identity`, and then require `instance_id`.
The native and WASM GUIs do not require identity and continue accepting older v1
servers.

For a future external integration's URL reconfiguration, URL A reporting UUID X
and replacement URL B reporting the same UUID X represent the same installation
and can retain the same config entry/device. UUID Y at the new URL identifies a
different logical installation. Restoring or migrating the data directory
preserves X; no network or tester identity is used for this decision.

### Client compatibility

Clients should check the service identifier, require a supported API major,
check capability membership for features they need, and ignore unknown
capability strings and optional JSON fields. Native remote and remote WASM GUIs
validate service and API major before opening their state WebSocket. Missing or
malformed discovery, a wrong service, or an unsupported major produces a clear
terminal connection error without starting synchronization; retry requires
recreating the remote connection (or reloading the browser). Other discovery
client errors are also terminal, except HTTP 408, 425, and 429. Those responses,
HTTP 5xx, and temporary network failures use the existing bounded reconnect
backoff. Local/direct USB and WebUSB operation do not use HTTP discovery.

### Integration contract

The initial external-integration v1 contract covers this surface:

| Endpoint | Capability | Meaning |
| --- | --- | --- |
| `GET /api/info` | Discovery itself | Service identity and compatibility handshake |
| `GET /api/info` | `instance.identity` | Stable UUID of the persistent server installation |
| `GET /api/status` | `state.status` | Authoritative current snapshot |
| `GET /api/ws` | `state.websocket` | Authoritative state and telemetry event stream |
| `GET /api/recipes` | `recipes.list` | Authoritative saved-recipe library |
| WebSocket recipe events | `recipes.events` | Initial library, recipe upserts and deletions |
| `POST /api/recipes/{id}/start` | `recipes.start` | Start by immutable saved-recipe ID, capturing a server-resolved recipe/provenance snapshot |
| `POST /api/cycle/stop` | `cycles.stop` | Explicitly stop the server-owned cycle execution |

### WebSocket synchronization

The WebSocket initially sends `Snapshot`, then `RecipeLibrary`; subsequent
state, sample, cycle-sample and recipe events maintain authoritative client
views. Clients apply each initial resource as it arrives, but accept commands
only after both `Snapshot` and `RecipeLibrary` have arrived, in either order.
Commands issued during discovery or initial synchronization are rejected rather
than deferred. Unknown compatible event tags are ignored, including during
initial synchronization. Malformed JSON or invalid payloads for known event tags
remain protocol errors; they are logged and skipped. Incompatible changes to
existing event semantics still require a new machine API major.
Mutating endpoints still require `X-EBC-Command: 1` and the existing origin
policy. The saved-recipe start body accepts an optional `execution_name`.
Other existing routes remain available, but are not implicitly part of this
initial external-integration compatibility commitment.

### Capabilities and versioning

`/api/info` capabilities mean “this implementation supports this integration
feature.” `/api/status` → `capabilities` instead means “this operation is
currently allowed by authoritative device/controller state.” Static support
never changes with connection, test, cycle, or calibration state. The server
still decides whether each requested operation is currently legal.

A new machine API major is required when a change incompatibly removes a
required route or WebSocket event semantic, changes an existing contract field's
type or meaning, changes an existing request body, or changes a command's
semantics so a v1 client cannot safely use it. Adding optional JSON fields,
routes, capability strings, safely ignorable WebSocket event variants, or new
features discoverable by capability does not require a major bump. Application
releases may change freely while the compatible machine API remains v1.
`/api/info` remains the version-neutral handshake even for future majors; there
is no `/api/v1/` route tree.

## Command headers and origin checks

Every mutating `POST`, `PUT`, and `DELETE` requires `X-EBC-Command: 1`; the remote UI sends it and API
errors are displayed in the connection panel. Browser WebSockets require an
`Origin`. By default an HTTP or HTTPS origin must match `Host`; when TLS terminates or
the public host differs at a reverse proxy, set `EBC_ALLOWED_ORIGIN` to the exact
external value such as `https://battery.example.com`. Forward the original
`Origin`, support WebSocket upgrades, and do not strip `X-EBC-Command`.

The custom header and origin checks reduce accidental cross-site commands but
are not authentication or authorization. Treat the server as a hardware control
endpoint: expose it only on a trusted LAN, or place it behind an HTTPS reverse
proxy with authentication and WebSocket support. Do not publish port 8080
directly to the internet.

## Endpoints

All endpoints are under `/api`:

| Method | Path | Purpose |
| --- | --- | --- |
| `GET` | `/api/info` | Static machine API identity, version and capabilities |
| `GET` | `/api/status` | Current authoritative snapshot |
| `GET` | `/api/history` | Measurement history as JSON |
| `GET` | `/api/history.csv` | Measurement history as CSV |
| `GET` | `/api/runs` | Archived run summaries |
| `GET` | `/api/runs/{id}` | Run summary and bounded presentation samples |
| `GET` | `/api/runs/{id}/history.csv` | Full-resolution archived run CSV |
| `GET` | `/api/cycles` | Execution summaries, including the current cycle |
| `GET` | `/api/cycles/{id}` | Cycle summary, bounded samples, and child run summaries |
| `GET` | `/api/cycle/history.csv` | Current/latest full-resolution cycle telemetry |
| `GET` | `/api/cycles/{id}/history.csv` | Cycle telemetry by execution ID |
| `GET` | `/api/ws` | Snapshot/sample/cycle-sample WebSocket stream |
| `GET` | `/api/recipes` | Full authoritative saved-recipe library |
| `POST` | `/api/recipes` | Create a saved recipe |
| `PUT` | `/api/recipes/{recipe_id}` | Update name and recipe with `expected_revision` |
| `DELETE` | `/api/recipes/{recipe_id}` | Delete with `expected_revision` |
| `POST` | `/api/recipes/{recipe_id}/start` | Start the actor-resolved saved recipe with optional `execution_name` |
| `GET` | `/api/recipes/{recipe_id}/export` | Download portable version-1 JSON |
| `POST` | `/api/recipes/import` | Import portable JSON as a new local identity |
| `POST` | `/api/connect`, `/api/disconnect` | Serial connection control |
| `POST` | `/api/test/start` | `StartTestRequest` JSON envelope (`config` and optional `name`) |
| `POST` | `/api/test/adjust` | Raw test configuration JSON |
| `POST` | `/api/test/stop`, `/api/test/resume` | Test lifecycle |
| `POST` | `/api/cycle/start` | `StartCycleRequest` JSON envelope (`recipe` and optional `name`) |
| `POST` | `/api/cycle/stop` | Stop the active cycle execution |
| `POST` | `/api/runs/{run_id}/name` | Rename or clear a manual run name |
| `POST` | `/api/cycles/{execution_id}/name` | Rename or clear any persisted cycle execution name |
| `POST` | `/api/calibration` | JSON calibration command |

## Start and rename requests

Manual runs have an immutable, server-assigned `run_id`; cycle executions have
an immutable, server-assigned `execution_id`. Their optional names are editable,
need not be unique, and may be cleared without changing either ID. A cycle's
device-step child runs are linked to their parent by `CycleRunContext` and always
have `name: null`. Saved recipe names and execution names are not part of
`CycleRecipe`.

### Manual test: `POST /api/test/start`

The canonical manual start body wraps the test configuration and optional name:

```json
{
  "config": {
    "mode": "discharge_constant_current",
    "current_ma": 1000,
    "cutoff_voltage_mv": 3000,
    "cutoff_time_min": 0
  },
  "name": "Cell A capacity"
}
```

### Ad-hoc cycle: `POST /api/cycle/start`

The canonical cycle start body similarly wraps the recipe and execution name:

```json
{
  "recipe": {
    "steps": [
      {
        "type": "rest",
        "duration_seconds": 60
      }
    ],
    "repeat_count": 1
  },
  "name": "Formation pass"
}
```

### Rename or clear a name

Rename a manual run with `POST /api/runs/{run_id}/name` or a cycle execution
with `POST /api/cycles/{execution_id}/name`. Both accept `{"name":"New name"}`;
send `{"name":null}` or an empty/whitespace-only string to clear the name.

## Saved recipes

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

See [recipes](recipes.md) for portable JSON and charging timeouts, and [history](history.md) for response types and CSV exports.
