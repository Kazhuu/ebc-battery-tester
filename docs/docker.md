# Docker

To run this checkout, [build a local image](#local-source-build). The
examples below use `ghcr.io/kazhuu/ebc-battery-tester` when available.

Use a trusted network: the published port allows hardware control without
authentication. See [reverse proxy and access control](configuration.md#reverse-proxy-and-access-control).
Check the serial path and create a writable data directory before starting.

Pull and run the published image:

```bash
docker pull ghcr.io/kazhuu/ebc-battery-tester:latest
docker run -d --name ebc-battery-tester \
  --restart unless-stopped \
  --device /dev/ttyUSB0:/dev/ttyUSB0 \
  --group-add "$(stat -c '%g' /dev/ttyUSB0)" \
  -p 8080:8080 \
  -v /srv/ebc-battery-tester:/data \
  ghcr.io/kazhuu/ebc-battery-tester:latest
```

Open `http://SERVER:8080/`. The image compiles the server without GUI/X11
dependencies and includes the Trunk-built WASM assets, CA certificates, and the
runtime `libudev` library. It does not contain a compiler, browser, VNC, or
desktop stack. Its health check calls the existing `/api/status` endpoint using
the server binary itself.

## Docker Compose

`docker-compose.yml` consumes the published image without compiling from source.
The defaults are UID/GID `1000:1000`, port `8080`, device `/dev/ttyUSB0`,
and `./data` beside the Compose file. On Linux, create the data directory
as your regular user before starting the container so Docker doesn't create
it as root. Run these commands from the repository root:

```bash
mkdir -p ./data
docker compose pull
PUID="$(id -u)" PGID="$(id -g)" SERIAL_GID="$(stat -Lc '%g' /dev/ttyUSB0)" \
  docker compose up -d
```

Set overrides in `.env` to reuse them on subsequent starts. `EBC_DEVICE`
selects the host serial port and `EBC_PORT` sets the published HTTP port.
Set `SERIAL_GID` to the numeric group owner of the selected device
(`stat -Lc '%g' /dev/ttyUSB0`). Compose adds this supplementary group
without requiring `privileged: true`.

For an existing installation, set `EBC_DATA_PATH` to the existing data
directory before starting to retain the server identity, recipes and history.
For example, an Unraid `.env` might include:

```dotenv
PUID=99
PGID=100
EBC_DATA_PATH=/mnt/user/appdata/ebc-battery-tester
```

Compose does not force pulls on every start; use `docker compose pull` explicitly
when updating. Ensure the host data directory is writable by
the configured `PUID`/`PGID`.

In server/native serial mode, leave the Linux `ch341` or `cp210x` driver attached. Do not
install an unbind udev rule: the server needs the resulting `/dev/ttyUSB*`
device. On Windows, use the adapter's serial driver for the native app.

## Local source build

Build a local image from the repository root:

```bash
docker build -t ebc-battery-tester:local .
# Or, on an amd64 Podman host (use arm64 on an arm64 host):
podman build --format docker --build-arg TARGETARCH=amd64 -t ebc-battery-tester:local .
```

Buildx supplies `TARGETARCH` automatically. For Podman, pass the architecture
explicitly and use a matching host or configured emulation. Use the local image
in the run example, or set `EBC_IMAGE=ebc-battery-tester:local` for Compose.
The Podman `--format docker` flag preserves the Dockerfile's health check;
Podman's default OCI-format build omits that Docker-specific configuration.

For a hardware-free test, see [mock mode](server.md#mock-mode).
