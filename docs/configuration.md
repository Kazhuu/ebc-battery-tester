# Server configuration

The server accepts these environment variables:

| Variable | Default | Meaning |
| --- | --- | --- |
| `EBC_HTTP_ADDR` | `0.0.0.0:8080` | HTTP listen address |
| `EBC_SERIAL_PORT` | `/dev/ttyUSB0` | Serial device path |
| `EBC_DATA_DIR` | `/data` | Persistent state directory |
| `EBC_STATIC_DIR` | `dist` | Trunk static asset directory |
| `EBC_MOCK` | `false` | Use the simulated device |
| `EBC_MDNS` | `true` | Advertise the server on the LAN; `false` disables mDNS |
| `EBC_ALLOWED_ORIGIN` | unset | Exact browser `Origin` accepted behind a reverse proxy |
| `RUST_LOG` | `info` in Docker | Rust log filter |

The [Docker image](../Dockerfile) sets `EBC_STATIC_DIR=/app/dist`.
For Compose substitutions such as `EBC_PORT`, `EBC_DEVICE` and `EBC_DATA_PATH`,
see [Docker Compose](docker.md#docker-compose). To pass additional server variables
such as `EBC_MDNS` or `EBC_ALLOWED_ORIGIN`, include them in the service's
`environment` section.

## Reverse proxy and access control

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

## Persistent identity

Persist `/data`. On first startup, the server generates a random UUID-v4 and
stores its canonical lowercase hyphenated text plus a newline in
`/data/instance-id`. Existing installations without that file receive an identity
automatically on their first upgraded startup. The file is retained across
restarts and upgrades; an unreadable, empty, or malformed existing identity
fails startup and is preserved for operator intervention, never silently replaced.
Backups and restores that include this file retain the same installation identity.
Copying the entire data directory also copies that logical identity: use
independently provisioned persistent state for an independent second server,
rather than running two live clones with the same identity.

## Durability and shutdown

Metadata replacement and run archival use write, sync, rename, and directory
sync. Samples are append-only and flushed with `sync_data` at least once per
second while reports arrive, and are flushed on orderly stop/shutdown. On load,
one torn final CSV row is truncated; corruption in a complete row is rejected.
SIGTERM/SIGINT performs graceful actor shutdown and flushing. SIGKILL or power
loss cannot run cleanup and may lose the not-yet-synced tail (normally up to the
one-second sync interval), but previously synced rows and atomically replaced
metadata remain recoverable.

See [history](history.md) for file layouts and [LAN discovery](discovery.md) for identity checks.
