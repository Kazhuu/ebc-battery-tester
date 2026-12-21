# EBC-A20 Battery Tester

Open-source software for controlling the **ZKETECH EBC-A20**. Charge and
discharge batteries, automate a sequence of tests, and compare how much
capacity different cells deliver under the same load.

[Open the web app](https://mauri.codes/ebc-battery-tester/) ·
[Download for Windows or Linux](https://github.com/Kazhuu/ebc-battery-tester/releases) ·
[Run a server](docs/server.md) ·
[Documentation](#documentation)

The hosted app and downloads may differ from this checkout. To try the
features shown below, [build from source](#building-from-source) or
[run the mock server](#try-it-without-a-tester).

![A charge, rest and discharge cycle with live voltage, current, energy and capacity readings](images/app.png)

*The voltage rises during charging, settles during rest, then falls as the
cell discharges. Screenshots in this guide use simulated data.*

## Features

- **Test a battery.** Discharge at constant current (CC) or constant power
  (CP), or charge at constant voltage (CV).
- **Watch a test.** Plot voltage, current or power against time, capacity
  or energy. Switch between the current run and the entire cycle.
- **Repeat a procedure.** Combine charge, discharge and rest steps in a
  recipe. Save it, share it as JSON or run it several times.
- **Monitor from another device.** Connect the tester to a server and
  check progress from a phone, tablet or desktop.
- **Compare results.** Browse server history, overlay up to four runs and
  export full-resolution measurements as CSV.

## Getting started

Choose where to plug in the tester. Only one application or browser tab
can control the USB connection at a time.

| How you want to test | Where to connect the cable | What needs to stay open |
| --- | --- | --- |
| [Desktop app](#desktop-app) | Windows or Linux PC | The desktop app |
| [WebUSB](#webusb) | Computer running desktop Chrome or Edge | The browser tab |
| [Remote server](#remote-server) | A computer or NAS running `ebc-server` | The server process |

Use the tester's **USB-to-serial cable**. A regular mini-USB cable fits the
socket but lacks the serial adapter. The desktop app and server use the
operating system's serial driver for CH340 or CP210x adapters. Direct
WebUSB supports CH340 only.

> [!IMPORTANT]
> Check the battery manufacturer's voltage, current and temperature limits
> before starting. Confirm the displayed voltage and polarity, and
> [read the safety notes](#safety-and-limitations). You can also
> [try the interface without hardware](#try-it-without-a-tester).

### Desktop app

1. Download the [native application](https://github.com/Kazhuu/ebc-battery-tester/releases)
   for your platform and plug in the tester.
2. Launch the app, choose the tester's serial port under **USB Device**
   and click **Connect**. Use **Refresh** if you plugged it in after launch.
3. Check the model and readings under **Live Data**.

Keep the normal serial driver installed. If you previously switched to
WinUSB for browser access, restore the serial driver first.

The same desktop app can connect to a [remote server](docs/discovery.md)
by URL or through **Discovered servers**.

### WebUSB

1. Follow the [Windows or Linux driver instructions](docs/webusb.md).
   These changes are only needed for direct browser access.
2. Open [EBC Battery Tester](https://mauri.codes/ebc-battery-tester/)
   in a WebUSB-capable browser.
3. Click **Add USB device**, grant access to the adapter, select it and
   click **Connect**.

Keep the tab open and the computer awake throughout the test. To use
Firefox, Safari or a phone, connect through a server instead.

### Remote server

The server controls the tester and records the measurements. You can close
the browser, then reopen the server URL on another device to follow the same
test. The desktop app and browser can both use the same saved recipes.

The server has **no built-in authentication**. Use a trusted network and
never expose the control port directly to the internet.

To run from this checkout on Linux with Docker Compose, verify the tester's
serial port and replace `/dev/ttyUSB0` below if necessary:

```bash
docker build -t ebc-battery-tester:local .
mkdir -p ./data
export EBC_DEVICE=/dev/ttyUSB0 EBC_DATA_PATH=./data
EBC_IMAGE=ebc-battery-tester:local PUID="$(id -u)" PGID="$(id -g)" \
  SERIAL_GID="$(stat -Lc '%g' "$EBC_DEVICE")" docker compose up -d
```

Open `http://SERVER:8080/`, replacing `SERVER` with the host's address.
Check the device status before starting a test. Keep `./data` when you
upgrade or move the server: it holds your recipes, history and server identity.

[Docker setup](docs/docker.md) · [Run without Docker](docs/server.md) ·
[Configuration](docs/configuration.md) · [iPhone and iPad](docs/server.md#install-on-iphone-or-ipad)

### Try it without a tester

From the repository root, build the image and run a simulated tester.
This uses a separate data volume and needs no USB access.

```bash
docker build -t ebc-battery-tester:local .
docker run --rm -p 127.0.0.1:8080:8080 \
  -e EBC_MOCK=true -e EBC_MDNS=false \
  -v ebc-mock:/data ebc-battery-tester:local
```

Open [localhost:8080](http://127.0.0.1:8080/) and check that the model
is **EBC-MOCK**. If port 8080 is already in use, change the host port
or follow the [mock mode guide](docs/server.md#mock-mode).

## Run a test

Under **Control**, choose a device mode, enter the setpoints and cutoffs,
and verify the units. Give the run a name such as `Cell A` so you can find
it later. Click **Start** and check that the tester reports the expected
mode and current.

To see how voltage changes as the battery delivers charge, choose
**Voltage** as the metric and **Capacity** as the X axis.

![A simulated 1 A discharge plotted against delivered capacity in mAh](images/live.png)

## Automate a battery test

A **recipe** is a reusable list of steps. A **cycle** is one execution
of that recipe. For example, to compare several cells under the same
conditions, you could use this sequence:

| Step | Purpose |
| --- | --- |
| CV charge | Bring the cell to the chosen charge cutoff. |
| Rest | Let the voltage settle for a fixed time. |
| CC discharge | Measure the capacity delivered down to the cutoff voltage. |

1. In **Cycle / Recipe**, choose the first step and set its limits.
2. Use **Add step** for each subsequent operation. Set **Repeat whole recipe**
   to `1` for a single pass.
3. Enter a recipe name and click **Save as new**. Give each execution a
   distinct name so you can tell the cells apart.
4. Review the steps, then click **Start saved recipe**. Select **Whole cycle**
   to see the rest periods and device steps on one timeline.

<details>
<summary>Screenshot: editing a three-step recipe with simulated settings</summary>

![Recipe editor showing CV charge, a 30-minute rest and CC discharge](images/recipe.png)

</details>

For CV charging, **Charging timeout** limits the whole charge step.
**Absorption timeout** starts when measured voltage first reaches the
target. The first limit reached triggers a Stop command; zero disables that limit.
A timeout alone does not mean the battery is fully charged.

See [Recipes and automated cycles](docs/recipes.md) for examples, file
sharing and [timeout behaviour](docs/recipes.md#charging-timeouts).

## History and comparison

When connected to a server, open **History**. Choose **Manual runs** for
individual tests or **Cycles** for complete executions. Open a cycle to
find the charge and discharge runs within it.

Use **Add to comparison** on up to four runs, then select **Comparison**.
The first run is the baseline. Choose **Use as baseline** on another run
to recalculate the differences in capacity and energy.

![Voltage versus capacity for three simulated cells discharged at 1 A](images/comparison.png)

Here, all three cells reached the same cutoff voltage. Cell A delivered
2,400 mAh, while cell C reached the cutoff after 1,880 mAh.

<details>
<summary>Screenshot: an archived run and its CSV export</summary>

![History detail with run settings, capacity, energy, voltage graph and Export CSV button](images/history.png)

</details>

Use **Export CSV** for a single run or **Export whole-cycle CSV** for
the complete timeline. [History and exports](docs/history.md) explains
which measurements are stored and how the plots are generated.

## Safety and limitations

- Stay within the ratings of the battery, tester, power supply and leads.
  Monitor the battery during testing. The example settings are illustrative.
- Use **Stop** to end a test and **Stop recipe** to cancel a cycle.
  Verify that the tester is inactive and the current has fallen to zero
  before changing connections.
- If communication is lost, check the physical tester. It may still be
  operating. Software timeouts require a running backend and working
  communication. Interrupted cycles do not resume automatically.
- Each process controls one EBC-A20. Other models, internal resistance
  tests, firmware updates and replay of CSV or `.dat` files are unsupported.

## Building from source

The project uses Rust, [egui](https://github.com/emilk/egui) and
[eframe](https://github.com/emilk/egui/tree/master/crates/eframe).
With [rustup](https://rustup.rs/) and the
[platform dependencies](docs/architecture.md#build-from-source) installed,
run the desktop app from the repository root:

```bash
cargo run --locked --bin ebc_battery_tester
```

## Documentation

| Topic | Guides |
| --- | --- |
| Connecting | [WebUSB](docs/webusb.md) · [Remote server](docs/server.md) · [LAN discovery](docs/discovery.md) |
| Hosting | [Docker and Compose](docs/docker.md) · [Server configuration](docs/configuration.md) |
| Testing batteries | [Recipes](docs/recipes.md) · [History and exports](docs/history.md) |
| Integrations | [HTTP and WebSocket API](docs/api.md) |
| Development | [Architecture and builds](docs/architecture.md) · [Physical control and safety](docs/physical-authority-model.md) · [Regression tests](tests/README.md) |
| Hardware | [Frame reference](FRAMES.md) · [Reverse-engineering notes](REVERSE_ENGINEERING.md) |

## Contributing

For a device issue, include the tester model, firmware version, operating
system, connection method and steps to reproduce it. The **Log** window
can help identify what the device reported. Remove private details before
sharing logs.

Run `./check.sh` before submitting code changes. For changes to device
control, see the [software-only regression tests](tests/README.md).

## Acknowledgements and license

Created by Mauri Mustonen. The protocol work builds on the
[EBC-A20 reverse-engineering article](https://pop.fsck.pl/hardware/zketech-ebc-a20.html)
and the [WebUsbSerialTerminal CH340 implementation](https://github.com/selevo/WebUsbSerialTerminal/blob/main/serial.js).
The project was [featured on Hackaday](https://hackaday.com/2026/06/18/battery-tester-gets-an-app-upgrade/).

[MIT license](LICENSE)
