# Architecture and development

Open-source control software for the ZKETECH EBC-A20 battery tester. It can run
as a persistent server with a browser UI, as a native desktop application, or
directly in a WebUSB-capable browser.

```mermaid
flowchart LR
    Browser[Browser / installed PWA] -->|same-origin HTTP + WebSocket| Server[ebc-server]
    Desktop[Native desktop GUI] -->|HTTP + WebSocket| Server
    Desktop -->|direct serial| Serial
    Server -->|serial, 9600 baud| Serial[CH340 or CP210x USB cable]
    Serial --> EBC[EBC-A20]
    Server --> Data[/data/session.json + samples.csv + runs/]
    WebUSB[Chromium direct WebUSB mode] -->|CH340 cable only| EBC
```

Only one process or browser may own the device at a time. Use a tester cable
with a USB-to-serial adapter; a plain mini-USB cable lacks the serial interface.
Native discovery includes CH340 and CP210x adapters by vendor ID. Check the
selected port before connecting, since other devices can share these IDs.
For CP210x in a browser, use the remote UI with the server's serial port.
Direct WebUSB uses CH340-specific initialization.

HTTP handlers and serial polling do not share an async-runtime worker: all
device lifecycle, protocol I/O, timing, and persistence are serialized by one
dedicated `ebc-device-actor` operating-system thread. HTTP requests communicate
with that single owner through messages.

## Modes

### Remote server (recommended)

The server owns the serial connection, persists measurements, serves the WASM
UI, and exposes its API on the same origin. Closing or reloading a browser
does not stop the test. Reopen
the page to reconnect to the running server.

Because the browser does not access USB in this mode, the UI works in current
Safari on iPhone, iPad, and desktop, Firefox, Chrome, Edge, and other modern
browsers. The Docker build compiles this mode as its default. HTTP, WebSocket,
and static files normally use the same origin; reverse-proxy deployments may
set `EBC_ALLOWED_ORIGIN` to one exact external origin.

### Native desktop

The desktop GUI offers two connection modes:

- **Local USB** — The app controls the tester through the computer's serial
  port. On orderly shutdown it attempts to stop the test and disconnect.
  Verify on the tester that current has fallen to zero.
- **Remote server** — Enter the URL or choose a server from
  [Discovered servers](discovery.md). The app uses HTTP and WebSocket to
  communicate with `ebc-server`, which owns the serial port and continues
  the test when you close the app.

### Direct WebUSB

Standalone Trunk builds and GitHub Pages
default to WebUSB. Add `?transport=remote` to use a same-origin server instead.
The Docker image defaults to remote mode. `?transport=webusb` and
`?transport=remote` always override the build default explicitly; a hash
override is also accepted, which is useful for an installed PWA launch.

Direct mode requires a secure context and WebUSB, currently provided by
Chromium-based desktop browsers such as Chrome and Edge. Firefox and Safari,
including iOS/iPadOS Safari, do not support direct WebUSB. The browser owns the
device in this mode, so do not close the page during a test.

See [server setup](server.md), [Docker](docker.md), or [direct WebUSB setup](webusb.md) for connection instructions.

## Physical-control safety model

[Physical-authority model](physical-authority-model.md) defines the
normative rules for physical observation, freshness, ownership, command
confirmation, Stop/Disconnect, cycle authority, telemetry, and transport
behavior. Changes to controller, cycle, report, transport, or physical-command
behavior must preserve that contract across server, native direct, and WebUSB
backends.

### Observation and command confirmation

An open physical connection does not prove inactivity or grant ownership.
After a server restart or any physical observation gap, saved history and
configuration are retained but physical ownership is invalidated. Potentially
active work is marked `recovered_uncertain`, device activity is unknown, and
the owned clock is stopped. Saved state cannot reclaim physical authority.
Fresh reports restore observation, not ownership or interrupted cycle execution.
An active recovered tester remains unowned; a fresh inactive report resolves
recovered work to `stopped` and permits an explicit new Start or eligible Continue.
While observation remains unknown, Start, Resume, Adjust, and Calibration are
rejected; explicit safety Stop and Disconnect remain available.

Start and Continue require explicit intent, an authorized physical write, and
then a fresh, causally eligible Active report in the expected mode. Pending
acquisition is bounded to ten seconds after successful write completion; at
equality expiry wins. Explicit Stop or earlier observation/connection loss also
ends acquisition. Eligible inactive reports may describe the previous mode;
they update observation but neither confirm nor extend acquisition. Pre-write
or tied-fence reports cannot confirm the command. A first Active report may
have zero current. `starting` and `stopping` express pending intent, not a
confirmed physical effect.

Compatible ordinary Idle ends an owned run as `stopped`; Finished ends it as
`completed`, which remains latched across later Idle. Firmware-inactive ends
Active control ownership and freezes owned time/energy but cannot distinguish
those terminal reasons. Only limited terminal classification and one final
counter reading remain attributable; a later compatible ordinary report can
resolve Stopped versus Completed. A public `running` status during that wait
is not continuing control authority: Start/Continue remains blocked until
resolution or explicit cancellation. Subsequent Active without a new explicit
acquisition remains unowned. Cycle Finished enters Settling and progression
waits for a **later** fresh, compatible inactive report with zero current; the
Finished report itself cannot satisfy that barrier. Firmware-inactive can
satisfy the later barrier without generating a sample row.

Recovered or unowned intervals never contribute owned metrics or bridge server
energy integration. Explicit Continue begins a new attributable segment while
retaining legitimate prior owned totals and elapsed time. The owned clock starts
at confirming Active receipt for a new Start, or resumes the preserved elapsed
value for Continue, never counting the unowned gap.

### Calibration, cycle reservations and Stop retries

Start and Calibration require telemetry from the current serial connection;
persisted or pre-disconnect voltage/activity values are never accepted as proof
that hardware is ready. All four calibration references must be staged on the
same uninterrupted calibration/connection context before Confirm is accepted,
in every backend. Unowned Active cannot calibrate. Normal authorized Start/Stop
may retain staged references; uncertainty, contradiction and reconnect clear them.
Manual Start, Continue, Adjust and calibration all obey an executing cycle's
reservation. Rest interrupts on Active or nonzero current; Settling interrupts
on Active or incompatible mode. Later recovery cannot resume either phase.

When physical observation is unknown, each explicit Stop retry sends a real
Stop frame, even if an earlier write succeeded and the test still says
`stopping`. A subsequent Active report also permits a new explicit retry;
immediate duplicate intent without a new report is deduplicated while observation
is fresh, bounded by its original freshness deadline and never renewed by a
no-frame acknowledgement. A successful write is not confirmation of inactivity.
An interrupted cycle does not own a later manual run or intercept its Stop. Manual Start is
rejected while a cycle owns orchestration, including Rest and Settling.

This safety Stop policy also applies to a newly opened connection before its
first report, and to stale previously inactive state. Deferred reports retain
their monotonic receipt time: dequeueing never renews their ten-second authority,
and reports received before a Start/Resume/Stop write completion cannot acknowledge
that later lifecycle intent. Fresh queued reports during Adjust or calibration
still observe the existing run and can revoke its ownership. A report whose mode
contradicts the owned configuration revokes
ownership before any owned measurements or TimerSync; live observation remains
visible, cycles interrupt, and returning to the expected mode does not reclaim
the run. Explicit Stop remains available. These rules are shared by server,
native direct, and WebUSB backends. See [boundary regression tests](../tests/README.md).

### Transport timing and integrity

Fragmented input retains the oldest byte's conservative receipt bound. Serial
driver backlog and outstanding WebUSB reads cannot become post-command evidence
merely because processing occurred later. Already-available input is reconciled
as a finite FIFO prefix before ordinary wire actions or autonomous progression,
without waiting for future reports or delaying explicit safety Stop behind that
barrier. Serial ingress uses a preceding serviced/drained boundary and WebUSB
uses transfer issuance as conservative receipt bounds, not exact hardware
arrival timestamps. Suspension or uncertain receive timing revokes authority
instead of refreshing it.

Physical writes and WebUSB resource cleanup have bounded host-side handling
(at most ten seconds per attempt while runnable). Timeout retires the uncertain
channel; late completions cannot affect a replacement session. Unresolved USB
resource cleanup/open quarantines that handle rather than reopening beneath a
late operation. Disconnect cleanup proceeds despite telemetry persistence errors;
neither write success nor resource close guarantees an electrically stopped tester.
Explicit Continue creates a new owned capacity segment in both direct and server
mode, excluding raw counter growth during unowned intervals. Direct Wh remains a
voltage-times-owned-capacity estimate, not the server's integrated Wh.

Inbound reports must pass normal XOR or the validated high-XOR firmware checksum
variant. Invalid checksums cannot refresh observation, record telemetry, or
satisfy the zero-current settling barrier for the next cycle step.

## Build from source

Rust 1.92 or newer is required. Linux builds also need the development package
for `libudev`; desktop builds need the normal eframe/X11 or Wayland development
libraries. Run these commands from the repository root.

```bash
# Native desktop GUI
cargo run --locked --bin ebc_battery_tester

# WASM UI (install wasm32-unknown-unknown and Trunk first)
rustup target add wasm32-unknown-unknown
cargo install --locked trunk --version 0.21.14
trunk serve

# Production headless server binary, with no GUI feature
cargo build --release --no-default-features --features server --bin ebc-server

# All formatting, native/server/WASM checks, tests, Clippy, and Trunk build
./check.sh
```

### Development and offline caching

Use `http://127.0.0.1:8080/#dev` during Trunk development. Development mode
unregisters only this app's service worker and clears only caches prefixed
`ebc-battery-tester-`. The production service worker is network-first, never
caches `/api`, derives a unique cache generation from each Trunk-generated page,
atomically populates a fresh generation, and removes only this app's older
caches after successful installation. A failed installation leaves the active
old cache in place, and no generated JS/WASM hash is hardcoded.

### Automated checks

The project contains unit tests for validation, recovery and command races,
run/sequence client deduplication and bounds, transport selection, mobile layout
ordering, exports, and server persistence. Automated tests do not replace a real-device check.

## Real hardware checklist

1. Verify the CH340 cable appears as `/dev/ttyUSB0` and note its numeric GID.
2. Confirm no other native app, container, or WebUSB tab owns the interface.
3. Start with the tester idle and no battery/load at unsafe limits.
4. Connect and verify model, firmware, voltage, and current readings.
5. Run a short low-current discharge and confirm live samples and stop behavior.
6. Download `/api/history.csv` and verify `/data/samples.csv` after restart.
7. Start another short test, close the remote browser, reopen it, and verify the test continued.
8. Restart the server during a controlled test and verify it reports recovery as uncertain without auto-starting.
9. Interrupt and restore serial communication during Starting, Running, and Stopping; verify an active report remains uncertain and an inactive report resolves to stopped.
10. During a controlled multi-minute run, compare the tester's display and cutoff behavior with and without `0x0A` timer sync before relying on it operationally.
11. Exercise charge, constant-power, adjustment, resume, and calibration only with appropriate instrumentation and safe limits.

The validated application protocol uses **9600 8O1** (odd parity); see the
[frame reference](../FRAMES.md). Older even-parity research claims must not be
applied to normal application control. Bootloader/recovery settings are a
separate, not independently validated context in the
[reverse-engineering notes](../REVERSE_ENGINEERING.md).

## Current limitations

- One device per process.
- No software capacity/percentage completion targets, internal-resistance test,
  plot image export, imported CSV/`.dat` replay,
  firmware update, or support guarantee for models other than EBC-A20.
- Server recovery is conservative and does not automatically restart a test.

## Protocol and firmware research

- [Frame reference](../FRAMES.md)
- [Reverse-engineering notes](../REVERSE_ENGINEERING.md)
- `extract_firmware_from_exe.py` extracts firmware images from the original
  Windows executable.
- `extract_firmware.py firmware-update.pcap firmware_extracted.bin` reconstructs
  an image from a USB capture.

The firmware files are not distributed by this project. The protocol work began
from the [ZKETECH EBC-A20 reverse-engineering article](https://pop.fsck.pl/hardware/zketech-ebc-a20.html)
and the [WebUsbSerialTerminal CH340 implementation](https://github.com/selevo/WebUsbSerialTerminal/blob/main/serial.js).
