# Direct WebUSB setup

Use a CH340 tester cable and a secure context (HTTPS or localhost).
For CP210x adapters, use the [remote server](server.md). Only one process
or browser may own the tester at a time.

Standalone Trunk builds and GitHub Pages
default to WebUSB. Add `?transport=remote` to use a same-origin server instead.
The Docker image defaults to remote mode. `?transport=webusb` and
`?transport=remote` always override the build default explicitly; a hash
override is also accepted, which is useful for an installed PWA launch.

Direct mode requires a secure context and WebUSB, currently provided by
Chromium-based desktop browsers such as Chrome and Edge. Firefox and Safari,
including iOS/iPadOS Safari, do not support direct WebUSB. The browser owns the
device in this mode, so do not close the page during a test.

## Driver setup

These driver changes apply only to direct WebUSB mode. Do not apply them to the
Docker server or native desktop mode.

### Windows

Use [Zadig](https://zadig.akeo.ie/) to replace the `USB Serial` device driver
with WinUSB: enable **Options > List All Devices**, select `USB Serial`, choose
WinUSB, and click **Replace Driver**. This removes the COM port until the CH340
driver is restored.

![Zadig Windows](../images/zadig-windows.png)

### Linux

The kernel `ch341` driver normally claims the interface. For a one-time direct
WebUSB session, identify the USB interface and unbind it, for example:

```bash
sudo sh -c 'echo "1-2.3:1.0" > /sys/bus/usb/drivers/ch341/unbind'
```

Grant the logged-in user access to USB vendor `1a86`, product `7523`, with an
appropriate udev rule. Avoid a permanent automatic unbind rule unless this host
is dedicated to WebUSB, because unbinding removes `/dev/ttyUSB0` from native and
server use.

For local development, see [Build from source](architecture.md#build-from-source).
