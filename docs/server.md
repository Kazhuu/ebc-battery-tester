# Remote server

The server owns the serial connection, persists measurements, serves the WASM
UI, and exposes its API on the same origin. Closing or reloading a browser
does not stop the test. Reopen
the page to reconnect to the running server.

Because the browser does not access USB in this mode, the UI works in current
Safari on iPhone, iPad, and desktop, Firefox, Chrome, Edge, and other modern
browsers. The Docker build compiles this mode as its default. HTTP, WebSocket,
and static files normally use the same origin; reverse-proxy deployments may
set `EBC_ALLOWED_ORIGIN` to one exact external origin.

The `X-EBC-Command` header and origin checks reduce accidental cross-site commands but
are not authentication or authorization. Treat the server as a hardware control
endpoint: expose it only on a trusted LAN, or place it behind an HTTPS reverse
proxy with authentication and WebSocket support. Do not publish port 8080
directly to the internet.

## Start the server

For a packaged server and browser UI, follow the [Docker guide](docker.md).
For a local build, install the [build prerequisites](architecture.md#build-from-source)
including Trunk and the WASM target. From the repository root, run:

```bash
EBC_WASM_DEFAULT_TRANSPORT=remote trunk build
EBC_HTTP_ADDR=127.0.0.1:8080 EBC_DATA_DIR=./data EBC_STATIC_DIR=./dist \
  EBC_SERIAL_PORT=/dev/ttyUSB0 \
  cargo run --release --no-default-features --features server --bin ebc-server
```

Replace `/dev/ttyUSB0` with the tester's serial port. Leave the serial driver
attached and close any other app or tab using the tester. Open
`http://127.0.0.1:8080/`, connect, and verify the readings before starting a test.
This example binds to loopback. For LAN access, see [configuration](configuration.md)
and [LAN discovery](discovery.md).

## Install on iPhone or iPad

Use the remote server URL in Safari, tap **Share**, then **Add to Home Screen**.
The installed PWA reconnects to the same server. iOS does not support direct
WebUSB, so use the server with the UI in remote mode. On narrow
screens the toolbar and controls reflow, Start or the active primary Stop action
appears before the graph, test settings follow it, and direct-USB selection and
connection actions use separate touch-friendly rows.

## Mock mode

Run the container without a serial device, using a separate volume for simulated data:

```bash
docker run --rm -p 127.0.0.1:8080:8080 -e EBC_MOCK=true \
  -v ebc-mock:/data ghcr.io/kazhuu/ebc-battery-tester:latest
```

If the mapped serial device exists, you can also use Compose. The
[Compose file](../docker-compose.yml) still maps the device in mock mode.
Use a separate `EBC_DATA_PATH` for simulated runs.

```bash
mkdir -p ./mock-data
PUID="$(id -u)" PGID="$(id -g)" EBC_DATA_PATH=./mock-data EBC_MOCK=true docker compose up
```

Or run it from source after building the web UI:

```bash
EBC_WASM_DEFAULT_TRANSPORT=remote trunk build
EBC_MOCK=true EBC_HTTP_ADDR=127.0.0.1:8080 EBC_DATA_DIR=./mock-data EBC_STATIC_DIR=./dist \
  cargo run --no-default-features --features server --bin ebc-server
```

Connect the simulated device in the browser, configure a test, and start it to
produce one sample per second.

## Recovery and physical safety

Closing a remote client leaves the server in control. A server restart or a
gap in observation invalidates ownership. Interrupted cycles never resume
automatically. A successful Stop write or Disconnect cannot guarantee physical
inactivity. Verify the tester directly if communication is lost.

See the [physical-control safety model](architecture.md#physical-control-safety-model),
[hardware checklist](architecture.md#real-hardware-checklist), and
[history and exports](history.md).
