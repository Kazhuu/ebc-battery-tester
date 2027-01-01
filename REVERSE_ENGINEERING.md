# EBC-A20 Firmware Reverse Engineering Notes

## Table of Contents

- [EBC-A20 Firmware Reverse Engineering Notes](#ebc-a20-firmware-reverse-engineering-notes)
  - [Table of Contents](#table-of-contents)
  - [Connection](#connection)
  - [Bootloader Protocol](#bootloader-protocol)
    - [Frame structure](#frame-structure)
    - [Commands](#commands)
    - [GET response (EBC-A20)](#get-response-ebc-a20)
    - [Device types](#device-types)
    - [Update sequence](#update-sequence)
  - [Memory Map](#memory-map)
  - [Firmware Dump via Read Memory](#firmware-dump-via-read-memory)
    - [Per-power-cycle read limit](#per-power-cycle-read-limit)
    - [Regions returning dummy data](#regions-returning-dummy-data)
  - [Reads Below `0x4000` (RAM, Not the Bootloader)](#reads-below-0x4000-ram-not-the-bootloader)
  - [Firmware Extraction from `eb.exe`](#firmware-extraction-from-ebexe)
  - [Firmware Extraction from USB pcap](#firmware-extraction-from-usb-pcap)
  - [Firmware Identity Check](#firmware-identity-check)
  - [Architecture Notes for Reverse Engineering](#architecture-notes-for-reverse-engineering)
  - [USB Traffic Capture](#usb-traffic-capture)
  - [Calibration Feature Notes](#calibration-feature-notes)
  - [Timer Sync Notes](#timer-sync-notes)
  - [Constant Current Charge Notes](#constant-current-charge-notes)
  - [Discharge Constant Current Notes](#discharge-constant-current-notes)
  - [Discharge Constant Power Notes](#discharge-constant-power-notes)
  - [Internal Resistance Test Notes](#internal-resistance-test-notes)

## Connection

The device communicates over a CH340 USB-serial adapter (VID `0x1A86`, PID `0x7523`).

- **Serial settings:** 9600 baud, 8E1 (8 data bits, even parity, 1 stop bit), both in normal operation and in the bootloader
- **Port:** `/dev/ttyUSB0` on Linux

To enter bootloader mode:

1. Hold the **ON** button (red) on the front panel
2. Flip the **power switch** on the back

The bootloader runs before the application firmware, so this works whatever firmware is installed. The device stays in bootloader mode as long as it has power. Closing and re-opening the serial port (dropping DTR) does **not** reset it — external power keeps it running.

---

## Bootloader Protocol

The vendor bootloader (4 KB at `0x8000–0x8FFF`) uses ST's **STM8 bootloader protocol** (the protocol of the STM8 ROM bootloader, described in ST's user manual UM0560), with one custom reply (GET). The STM32 UART bootloader protocol (AN3155) is nearly identical.

Its design matches ST's application note **AN2659**, *"STM8 in-application programming (IAP) using a customized user-bootloader"*: a user bootloader at the start of flash, activated by a pin at power-on (here the ON button), which redirects the interrupt vectors to the application's own vector table (here at `0x9000`). On STM8 this boot area can be write-protected with the UBC option byte, so an update can't overwrite the bootloader.

The MCU is an **STM8** (STM8S105/S005 class, inferred from the 2 KB of RAM and the peripherals used; the chip marking hasn't been checked yet). Evidence:

- The decoded firmware starts with an STM8 interrupt vector table (32 × `82` + 24-bit address) and disassembles cleanly as STM8 code
- The interrupt vectors used match the STM8S105 datasheet
- The update protocol matches ST's STM8 bootloader protocol exactly: same sync, commands, ACK/NACK, parity and baud

### Frame structure

| Step | Bytes sent | Response |
| --- | --- | --- |
| Sync | `7F` | `79` (ACK) |
| Command | `cmd` `cmd^0xFF` | `79` (ACK) |
| Address | 4 bytes big-endian + XOR checksum | `79` (ACK) |
| Length (read) | `N-1` `(N-1)^0xFF` | `79` (ACK) + N bytes |
| Data (write) | `N-1` then N bytes + XOR checksum | `79` (ACK) |

A refused request is answered with `1F` (NACK). **Flash data is XOR-ed with `0x45`** on the wire, in both directions (Write and Read) — the same encoding as the firmware images inside `eb.exe`. The bootloader removes it before writing to flash.

### Commands

| Command | Code | Complement | Notes |
| --- | --- | --- | --- |
| GET | `00` | `FF` | Version and device type (custom reply, below) |
| Read Memory | `11` | `EE` | The Windows software reads 128 bytes at a time |
| Go | `21` | `DE` | Followed by the address; `0x9000` starts the firmware |
| Write Memory | `31` | `CE` | 128-byte blocks |
| Erase | `43` | `BC` | Followed by `FF 00`: global erase |

### GET response (EBC-A20)

```text
05 10 09 87 5A 10 4B 79
```

- `0x05`: 6 bytes follow (N − 1)
- `0x10`: bootloader version (1.0)
- `0x09`: the **device type code** — identifies this unit as EBC-A20
- `87 5A 10 4B`: unknown. In ST's standard reply these bytes list the supported command codes (`00 11 21 31 43`); this bootloader puts the device type and these 4 bytes there instead
- `0x79` at the end is the trailing ACK

### Device types

`eb.exe` stores one firmware image per device type as a resource, and the resource ID is the device type code. The names below are the model names in each image's startup text (all of them also appear in `eb.exe`'s own list of supported models):

| Resource ID | Code | Device |
| --- | --- | --- |
| 6 | `0x06` | EBC-A10H |
| 9 | `0x09` | EBC-A20 |
| 36 | `0x24` | EBC-A01 |
| 51 | `0x33` | EBC-A05+ |
| 101 | `0x65` | EBC-A40L |
| 191 | `0xBF` | EBD-A20H |
| 231 | `0xE7` | EBD-B10H-72V |
| 271 | `0x10F` | unknown (no text in the image, only font bitmaps) |
| 283 | `0x11B` | EBC-B20H-72V |
| 284 | `0x11C` | EBC-B20H-108V |
| 391 | `0x187` | unknown (same family as 271) |
| 392 | `0x188` | unknown (same family as 271) |

IDs above 255 don't fit in the one-byte device type of the GET reply, so for those the mapping must be different.

### Update sequence

From `firmware-update.pcap` (EBC-A20, 11,536 bytes):

1. **Detect** (when the software connects): sync `7F` → GET → Read Memory of 2 bytes at `0x4002`
2. **Update**: GET → Read `0x4002` again → Erase (`43 BC`, `FF 00`)
3. **91 blocks**: Write Memory of 128 bytes from `0x9000` upwards, each followed by a Read Memory of the same 128 bytes to verify it. The last block is 16 bytes.
4. **Go** `0x9000`: the new firmware starts

About 0.35 s per block and 35 s in total, with no NACKs. The bootloader itself survives the global erase.

---

## Memory Map

```text
0x0000 – 0x07FF   RAM (2 KB; the stack is at the top)
0x4000 – 0x43FF   data EEPROM (1 KB): settings and calibration
0x4800 – 0x487F   option bytes
0x5000 – 0x57FF   peripheral registers
0x8000 – 0x8FFF   bootloader   (4 KB, flash)
0x9000 – 0xBD0F   firmware     (11,536 bytes, written as 91 blocks of 128 bytes; the last one is 16 bytes)
```

The end of flash is `0xBFFF` on a 16 KB part or `0xFFFF` on a 32 KB part; which one this is hasn't been confirmed yet.

The address `0x9000` is where the Windows update tool (`eb.exe`) writes the firmware image.

---

## Firmware Dump via Read Memory

Earlier attempts to read the firmware back with Read Memory (256-byte reads) gave the results below. Read Memory returns flash data **XOR-ed with `0x45`**, like the update files.

`dump_via_bootloader.py` is a read-only tool for further experiments (EEPROM, option bytes, the bootloader itself, the firmware). It only sends sync, GET, Read Memory and optionally Go, and it flags blocks that repeat data read at another address.

### Per-power-cycle read limit

The bootloader enforced a **read limit of approximately 6 × 256-byte blocks (1536 bytes) per power cycle**. After that it continues to ACK Read Memory commands but returns a repeated dummy 256-byte block instead of real flash data. The limit is not perfectly consistent — sometimes slightly more or fewer reads succeed before the dummy response kicks in.

To work around this: power cycle the device between read sessions and resume from the last known-good offset.

The Windows software's update does **not** run into this limit: in `firmware-update.pcap` all 91 verify reads (128 bytes each, 11,536 bytes in one power cycle) return exactly the written data. It is not known yet whether the limit counts bytes or commands, or whether a Write resets it.

### Regions returning dummy data

Even with correct power cycling, **four regions of the firmware** returned a single repeated 256-byte dummy block for every read attempt, regardless of how many power cycles were performed:

| Firmware offset | Flash address | Size | Status |
| --- | --- | --- | --- |
| `0x0000–0x05FF` | `0x9000–0x95FF` | 1536 B | Readable |
| `0x0600–0x0AFF` | `0x9600–0x9AFF` | 1280 B | **Dummy data** |
| `0x0B00–0x11FF` | `0x9B00–0xA1FF` | 1792 B | Readable |
| `0x1200–0x16FF` | `0xA200–0xA6FF` | 1280 B | **Dummy data** |
| `0x1700–0x1EFF` | `0xA700–0xAEFF` | 2048 B | Readable |
| `0x1F00–0x23FF` | `0xAF00–0xB3FF` | 1280 B | **Dummy data** |
| `0x2400–0x24FF` | `0xB400–0xB4FF` | 256 B | Readable |
| `0x2500–0x29FF` | `0xB500–0xB9FF` | 1280 B | **Dummy data** |
| `0x2A00–0x2D0F` | `0xBA00–0xBD0F` | 784 B | Readable |

**6416 bytes readable (55.6%), 5120 bytes dummy (44.4%).**

This is not hardware read protection. STM8 readout protection (ROP) is all-or-nothing and only blocks the SWIM debug interface, while the bootloader is ordinary code running on the chip and can read all of flash. The dummy data is the bootloader's own choice, or a side effect of the read limit above.

All readable bytes were verified to **match the firmware extracted from `eb.exe` exactly** (the XOR-ed form) — zero differences. This confirms the exe contains the correct and complete firmware image.

---

## Reads Below `0x4000` (RAM, Not the Bootloader)

A partial dump of `0x0000–0x1A00` was first taken to be the bootloader. On STM8, however, this range is **RAM** (`0x0000–0x07FF`) and unused address space (`0x0800–0x3FFF`); the bootloader is in flash at `0x8000–0x8FFF` and hasn't been read yet.

| Range | Observed | What it is |
| --- | --- | --- |
| `0x0000–0x00FF` | Looked like code | RAM used by the bootloader. It may really be code: the AN2659 example bootloader copies its flash-programming routine into RAM |
| `0x0100–0x01FF` | Mostly erased | RAM, mostly unused |
| `0x0200–0x06FF` | Dummy block | RAM |
| `0x0700–0x07FF` | Looked like code | RAM: the top, where the stack is |
| `0x0800–0x19FF` | Dummy block (looks like a lookup table) | No memory here |

These reads returned two distinct dummy blocks, probably what the bootloader sends for addresses it refuses or that have no memory behind them.

---

## Firmware Extraction from `eb.exe`

The Windows update tool embeds all device firmware images as **PE custom resources** in the `.rsrc` section. Each resource ID matches the device type code from the bootloader GET response (see [Device types](#device-types)).

```bash
python3 extract_firmware_from_exe.py eb.exe fw_out/
```

The EBC-A20 firmware is **resource ID 9** at PE file offset `0x145308`, size 11536 bytes. The resource is **XOR-ed with `0x45`** (no compression). It is sent to the bootloader in that form, and the bootloader removes the XOR before writing to flash.

Output (the script writes both forms):

| File | Content | SHA-256 |
| --- | --- | --- |
| `fw_out/firmware_id9_EBC-A20.bin` | plain STM8 code, as it is in flash | `1e5650e101a0d306041acc8c683ee7b4dfce9ef28dfbe3c2cb2d55a0ac34a306` |
| `fw_out/firmware_id9_EBC-A20.xor.bin` | as stored in `eb.exe` and sent over USB | `30bf63bc6412fa671561e739c79c2fe85bab2fc77ccce9005955f95baa6d3d37` |

---

## Firmware Extraction from USB pcap

Capture USB traffic during a firmware update with Wireshark (filter: `usb.idVendor == 0x1a86`). The Windows tool writes 128 bytes per block using Write Memory frames.

```bash
python3 extract_firmware.py firmware-update.pcap firmware_extracted.bin
```

The script filters **EP2 OUT Submit** packets from the CH340, scans for `31 CE` (Write Memory command + complement), validates address and data checksums, and reconstructs the flat binary. It filters by endpoint only, not by USB device address, so the capture must not contain another device sending on EP2 OUT. (In `firmware-update.pcap` another device uses EP `0x82` IN, which doesn't matter for this script.)

The pcap-extracted firmware is **byte-for-byte identical** to `fw_out/firmware_id9_EBC-A20.bin` (and the `.xor.bin` files are identical too).

---

## Firmware Identity Check

Before updating, the Windows software sends GET (which returns the device type) and reads 2 bytes from address `0x00004002`, which is in the **data EEPROM**:

- The capture returns `45 45`, i.e. `00 00` after removing the XOR, on a unit with working firmware
- What the software uses this value for is not known yet

---

## Architecture Notes for Reverse Engineering

The XOR-ed image starts with `C7 45 FF BF C7 45 F9 EF …`. With the XOR removed (the plain `.bin`) this is `82 00 BA FA 82 00 BC AA …`: an **STM8 interrupt vector table** (32 entries of `82` + 24-bit address; the first one is the reset vector, `0xBAFA` on the A20).

Recommended tools:

- **Ghidra** with the STM8 processor module [github.com/esaulenka/ghidra_STM8](https://github.com/esaulenka/ghidra_STM8) (language `STM8:BE:16:default`). Its decompiler fails on `JP (X)` / `CALL (X)`, which switch statements use; the fix is in the module's open pull request #14.
- **radare2**: `r2 -a stm8 -b 8 -m 0x9000 fw_out/firmware_id9_EBC-A20.bin`

Load the **plain** `.bin` (not the `.xor.bin`) and set the base address to `0x9000`, as that is where it is mapped in the device's address space.

The firmware binary from `eb.exe` is authoritative — the readable dump regions match it exactly, and the bootloader returned dummy data for the rest.

---

## USB Traffic Capture

To capture new application-level frames, record USB traffic with tshark while
the device is connected via the CH340:

```bash
tshark -i usbmon1 -w output.pcap
```

Then filter by device address in Wireshark (find the address first with `lsusb`):

```text
usb.device_address == 11
```

---

## Calibration Feature Notes

The calibration dialog has four reference point fields: low voltage, high
voltage, low current and high current. According to the manual the voltage
references should be 1 V and 4 V. Each field has its own calibrate button, and
pressing OK at the end closes the dialog.

All calibration frames use command byte `0x04` and follow the same 10-byte
frame structure as other commands. The sub-command byte in the second position
selects the operation:

| Sub-cmd | Operation             | Data    |
|---------|-----------------------|---------|
| `0x00`  | Set low voltage ref   | full mV |
| `0x01`  | Set high voltage ref  | full mV |
| `0x02`  | Set low current ref   | full mA |
| `0x03`  | Set high current ref  | full mA |
| `0x04`  | Confirm/close dialog  | —       |
| `0x05`  | Reset to factory calibration (firmware only, not seen in captures) | — |

The value is base240-encoded in bytes 3–4, using full mV or mA instead of the
mV/10 and mA/10 scaling used by other commands.

```text
[0xfa] [0x04] [sub] [value_h] [value_l] [0x00] [0x00] [0x00] [checksum] [0xf8]
```

Captured frames:

```text
Low voltage  3747mV → fa 04 00 0f 93 00 00 00 98 f8
High voltage 3758mV → fa 04 01 0f 9e 00 00 00 94 f8
Low current  3000mA → fa 04 02 0c 78 00 00 00 72 f8
High current 3001mA → fa 04 03 0c 79 00 00 00 72 f8
Confirm             → fa 04 04 00 00 00 00 00 00 f8
```

Sub-commands `0x00`–`0x03` write reference values to device RAM only. They take
effect immediately but are lost on the next power cycle. Sub-command `0x04`
(Confirm) commits all four values to non-volatile storage. Cancelling the dialog
without sending `0x04` leaves any already-sent values active in RAM until the
next power cycle, after which the previous stored calibration is restored.

**Firmware:** each of `0x00`–`0x03` stores the reference value, and at the end
of the next measurement averaging window (2048 ADC cycles) the firmware pairs it
with that window's averaged raw reading. So the reference voltage or current
must stay connected until then. There are **8 calibration points**, not 4: the
voltage points go to the low or the high voltage range depending on the measured
voltage (below or above ≈4.5 V), and the current points to the charge or the
discharge path depending on whether it is charging. So calibrating with 1 V and
4 V only adjusts the low voltage range. `0x04` saves all points to EEPROM
(`0x4088`). `0x05` resets them to the factory defaults in RAM (send `0x04`
afterwards to keep that).

---

## Timer Sync Notes

Both charge and discharge modes send an elapsed-minutes counter to the device
once per minute using command `0x0A`. The minute count is base240-encoded in
payload bytes 1–2. The device does not respond beyond its normal report frames.

```text
1 min → fa 0a 00 01 00 00 00 00 0b f8
2 min → fa 0a 00 02 00 00 00 00 08 f8
3 min → fa 0a 00 03 00 00 00 00 09 f8
```

**Firmware:** there is no handler for `0x0A`, so the device ignores it. It
counts the elapsed time itself.

---

## Constant Current Charge Notes

Settings cannot be adjusted while charging is active.

Resume charge with 3 A, 4.2 V, cutoff 0.1 A uses command `0x28`:

```text
fa 28 01 3c 01 b4 00 0a aa f8
```

**Firmware:** the command byte is mode (high nibble: `0` CC discharge, `1` CP
discharge, `2` charge) plus action (low nibble: `1` start, `8` continue, `7`
adjust, `2` stop, …), so `0x28` = charge + continue. The "cannot be adjusted"
limit is in the Windows software: the firmware accepts Adjust (`0x07`) in any
running mode, and while charging it updates the current and the cutoff current.

---

## Discharge Constant Current Notes

Settings can be adjusted on the fly using command `0x07`
(`AdjustDischargeConstantCurrent`). Encoding is the same as the start command:
current in mA/10, cutoff voltage in mV/10, time in minutes, all base240.

```text
200mA, 3.3V cutoff, no time limit → fa 07 00 14 01 5a 00 00 48 f8
```

**Firmware:** Adjust updates the current (`p1p2`) and the time limit (`p5p6`),
but **not the cutoff voltage** (`p3p4`), even though the frame carries it.

Resume after stop uses command `0x08`. Despite the current
`StopConstantCurrentDischarge` label in the code, the captured frame includes
current, cutoff voltage and time parameters — it behaves like a resume/continue
rather than a plain stop.

```text
100mA, 3.3V cutoff, no time limit → fa 08 00 0a 01 5a 00 00 59 f8
```

**Firmware:** confirmed. Action `8` is Continue: the same parameters as Start
(`0x01`), but the elapsed time and capacity keep their values. Stop is action
`2` (`0x02`).

---

## Discharge Constant Power Notes

Settings cannot be adjusted on the fly in this mode. Resume after stop uses
command `0x18` (`Continue`) with power in W, cutoff voltage in mV/10, and time
in minutes. The existing `continue_command()` in the code sends hardcoded zeros
for these parameters and is likely wrong.

```text
1W, 3.3V cutoff, no time limit → fa 18 00 01 01 5a 00 00 42 f8
```

**Firmware:** the "cannot be adjusted" limit is in the Windows software. The
firmware's Adjust (`0x07`) works in CP mode too and updates the power.

---

## Internal Resistance Test Notes

The Windows software has a dialog where the user inputs a test current in mA
and presses Test. Command `0x09` triggers a brief discharge at that current.
The current is encoded the same way as discharge commands: mA/10, base240.

```text
 200mA → fa 09 00 14 00 00 00 00 1d f8
1000mA → fa 09 00 64 00 00 00 00 6d f8
2000mA → fa 09 00 c8 00 00 00 00 c1 f8
```

The device responds with a discharge off-report containing the battery voltage
measured under load, then the fan spins briefly.

```text
fa 01 00 00 0f 93 00 09 00 00 00 01 01 5a 00 00 09 c7 f8
→ voltage=3747mV, current=0mA, mAh=9, power=1W, cutoff=3300mV
```

The Windows software calculates internal resistance from two consecutive voltage
readings: `R = (V_open_circuit − V_under_load) / I`. The pre-test open-circuit
voltage comes from a prior firmware report; the loaded voltage comes from this
response. A result of 0 mΩ means the voltage drop was below measurement
resolution — either a very low impedance battery or the pulse was too short to
produce a measurable ΔV.

**Firmware:** the test turns the fan on, applies the load at the test current
for **2 s**, measures the voltage under load, switches the load off and measures
again without load. The report sent right after carries `unloaded − loaded`
(probably in mV; 0 if negative) **in the capacity field**, once; later reports
show the capacity again. So in the example above, `mAh=9` is most likely the
voltage drop (9 mV), and `R = ΔV / I` can be computed from this single report.
Worth checking against the result the Windows software displays.
