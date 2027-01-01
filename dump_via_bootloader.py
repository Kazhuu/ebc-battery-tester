#!/usr/bin/env python3
"""
Read-only memory dump of a ZKETECH EBC tester through its vendor bootloader.

The bootloader (0x8000-0x8FFF) speaks ST's STM8 UART bootloader protocol
(AN2659) at 9600 8E1, with a custom GET reply that carries the device type.
This script only ever sends:

    0x7F  sync
    0x00  GET    (bootloader version, device type)
    0x11  READ   (memory, 256 bytes per request by default, --chunk 128 for the vendor's size)
    0x21  GO     only with --go: start the normal firmware at 0x9000 afterwards

It never sends ERASE (0x43), WRITE (0x31) or any other command; the send
function refuses them. So it cannot change the flash, the EEPROM or the option
bytes.

Usage:
    1. Hold the ON (red) button and switch the power on (the switch on the back).
    2. python3 dump_via_bootloader.py /dev/ttyUSB0 [output_dir] [--app] [--go]

Regions read by default, most valuable first:
    eeprom        0x4000-0x43FF   settings and the unit's factory calibration
    option_bytes  0x4800-0x487F   shows whether readout protection (ROP) is on
    bootloader    0x8000-0x8FFF   the vendor bootloader itself, if it allows it
    flash_probe   0xC000-0xC07F   hint for the flash size (16 KB vs 32 KB part)

Dummy data: earlier dump attempts (REVERSE_ENGINEERING.md) saw the bootloader
return a repeated dummy block after about 1.5 KB per power cycle and for some
regions, while the vendor update's verify reads return all 11.5 KB correctly.
So the script warns when a block repeats data already seen at another
address. If that happens, power-cycle into the bootloader again and read the
remaining regions separately (--only).
With --app also:
    application   0x9000-0xFFFF   the installed firmware (stops at the first failed read)

At 9600 baud this takes roughly 7 s for the bootloader, 2 s for the EEPROM and
45 s for the application area.

Each region is saved twice in output_dir:
    <name>_<start>-<end>.raw.bin   bytes exactly as received (XOR-ed with 0x45)
    <name>_<start>-<end>.bin       with the XOR removed (the real memory contents)
plus summary.txt.

If nothing answers the sync: check the tester is in bootloader mode, the port
is right, and no other program (the Windows app, ModemManager, the Rust app)
has the port open.
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path
from typing import Protocol

ACK = 0x79
NACK = 0x1F
SYNC = 0x7F
CMD_GET = 0x00
CMD_READ = 0x11
CMD_GO = 0x21
ALLOWED_COMMANDS = {CMD_GET, CMD_READ, CMD_GO}  # never ERASE (0x43) / WRITE (0x31)

XOR_KEY = 0x45
CHUNK = 256  # max per READ (AN2659); fewer commands if the limit counts commands
APP_START = 0x9000

DEFAULT_REGIONS: list[tuple[str, int, int]] = [
    ("eeprom", 0x4000, 0x43FF),
    ("option_bytes", 0x4800, 0x487F),
    ("bootloader", 0x8000, 0x8FFF),
    ("flash_probe", 0xC000, 0xC07F),
]
APP_REGION = ("application", 0x9000, 0xFFFF)


class SerialLike(Protocol):
    def write(self, data: bytes) -> int | None: ...
    def read(self, size: int = 1) -> bytes: ...
    def flush(self) -> None: ...
    def reset_input_buffer(self) -> None: ...


class BootloaderError(Exception):
    """No answer, a wrong answer, or a timeout."""


class Nack(BootloaderError):
    """The bootloader refused a request (0x1F)."""


def xor_decode(data: bytes) -> bytes:
    return bytes(b ^ XOR_KEY for b in data)


def _xor_all(data: bytes) -> int:
    x = 0
    for b in data:
        x ^= b
    return x


class Bootloader:
    def __init__(self, port: SerialLike, verbose: bool = False) -> None:
        self.port = port
        self.verbose = verbose

    # -- low level ---------------------------------------------------------
    def _send(self, data: bytes) -> None:
        if self.verbose:
            print(f"  PC> {data.hex(' ')}")
        self.port.write(data)
        self.port.flush()

    def _read_exact(self, n: int) -> bytes:
        data = self.port.read(n)
        if self.verbose and data:
            print(f"  <DEV {data.hex(' ')}")
        if len(data) != n:
            raise BootloaderError(f"timeout: expected {n} bytes, got {len(data)}")
        return data

    def _expect_ack(self, what: str) -> None:
        b = self._read_exact(1)[0]
        if b == ACK:
            return
        if b == NACK:
            raise Nack(f"NACK after {what}")
        raise BootloaderError(f"unexpected byte 0x{b:02X} after {what}")

    def _command(self, cmd: int) -> None:
        if cmd not in ALLOWED_COMMANDS:
            raise ValueError(f"command 0x{cmd:02X} is not allowed in this read-only tool")
        self._send(bytes([cmd, cmd ^ 0xFF]))
        self._expect_ack(f"command 0x{cmd:02X}")

    def _send_address(self, addr: int) -> None:
        a = addr.to_bytes(4, "big")
        self._send(a + bytes([_xor_all(a)]))
        self._expect_ack(f"address 0x{addr:04X}")

    def recover(self) -> None:
        """After an error: let the bootloader time out, then drop stale input."""
        time.sleep(0.5)
        self.port.reset_input_buffer()

    # -- commands ----------------------------------------------------------
    def sync(self, attempts: int = 10) -> None:
        for _ in range(attempts):
            self.port.reset_input_buffer()
            self._send(bytes([SYNC]))
            b = self.port.read(1)
            if b == bytes([ACK]):
                return
            if b == bytes([NACK]):
                return  # already synchronised: it took 0x7F as an unknown command
            time.sleep(0.2)
        raise BootloaderError("no answer to sync: is the tester in bootloader mode?")

    def get(self) -> bytes:
        """Returns the GET payload: [version, device type, ...]."""
        self._command(CMD_GET)
        n = self._read_exact(1)[0]
        payload = self._read_exact(n + 1)
        self._expect_ack("GET data")
        return payload

    def read(self, addr: int, length: int) -> bytes:
        """READ length bytes (1..256); returns them as received (XOR-ed)."""
        if not 1 <= length <= 256:
            raise ValueError("READ length must be 1..256")
        self._command(CMD_READ)
        self._send_address(addr)
        n = length - 1
        self._send(bytes([n, n ^ 0xFF]))
        self._expect_ack(f"READ length at 0x{addr:04X}")
        return self._read_exact(length)

    def go(self, addr: int) -> None:
        self._command(CMD_GO)
        self._send_address(addr)


def dump_region(
    bl: Bootloader, start: int, end: int, seen: dict[bytes, int], chunk_size: int = CHUNK
) -> tuple[bytes, str | None, list[str]]:
    """Read [start, end] in chunk_size steps. Stops at the first failure.
    seen maps every non-uniform block read so far (in any region) to its address.
    Returns (raw bytes read, error message or None, repeated-block notes)."""
    raw = bytearray()
    repeats: list[str] = []
    addr = start
    while addr <= end:
        length = min(chunk_size, end - addr + 1)
        try:
            chunk = bl.read(addr, length)
        except BootloaderError as e:
            if raw:
                print()  # end the progress line
            bl.recover()
            return bytes(raw), f"stopped at 0x{addr:04X}: {e}", repeats
        if len(set(chunk)) > 1:  # uniform blocks (e.g. erased) repeat legitimately
            first = seen.setdefault(chunk, addr)
            if first != addr:
                repeats.append(f"0x{addr:04X}=0x{first:04X}")
        raw += chunk
        addr += length
        print(f"\r  0x{addr - 1:04X} / 0x{end:04X}", end="", flush=True)
    print()
    return bytes(raw), None, repeats


def describe_eeprom(plain: bytes, base: int = 0x4000) -> list[str]:
    """Interpret the stock firmware's EEPROM layout (see docs/hardware.md)."""
    lines = []

    def byte_at(a: int) -> int | None:
        i = a - base
        return plain[i] if 0 <= i < len(plain) else None

    def word_at(a: int) -> int | None:
        i = a - base
        return int.from_bytes(plain[i : i + 2], "big") if 0 <= i and i + 2 <= len(plain) else None

    magic = byte_at(0x4007)
    if magic is not None:
        state = "settings present" if magic == 0xA5 else "not initialised by the stock firmware"
        lines.append(f"  EEPROM 0x4007 magic: 0x{magic:02X} ({state})")
    calib = [word_at(0x4088 + 2 * i) for i in range(16)]
    if all(w is not None for w in calib):
        raw, ref = calib[:8], calib[8:]
        names = ["V low range", "V high range", "I charge", "I discharge"]
        lines.append("  factory calibration (EEPROM 0x4088, raw ADC -> reference):")
        for k, name in enumerate(names):
            lines.append(
                f"    {name:13s} raw {raw[2 * k]:5} / {raw[2 * k + 1]:5}   ref {ref[2 * k]:5} / {ref[2 * k + 1]:5}"
            )
    return lines


def main() -> int:
    ap = argparse.ArgumentParser(description="Read-only memory dump through the EBC bootloader")
    ap.add_argument("port", help="serial port, e.g. /dev/ttyUSB0")
    ap.add_argument("out_dir", nargs="?", default="bootloader_dump", help="output directory")
    ap.add_argument("--app", action="store_true", help="also read the application area 0x9000-0xFFFF")
    ap.add_argument("--go", action="store_true", help="start the normal firmware (GO 0x9000) when done")
    ap.add_argument(
        "--only",
        metavar="NAMES",
        help="comma-separated regions to read: eeprom,option_bytes,bootloader,flash_probe,application",
    )
    ap.add_argument("--chunk", type=int, choices=(128, 256), default=CHUNK, help="bytes per READ (default 256)")
    ap.add_argument("--timeout", type=float, default=1.0, help="serial read timeout in seconds")
    ap.add_argument("-v", "--verbose", action="store_true", help="print every byte exchanged")
    args = ap.parse_args()

    regions = list(DEFAULT_REGIONS) + ([APP_REGION] if args.app else [])
    if args.only:
        wanted = {n.strip() for n in args.only.split(",") if n.strip()}
        known = {r[0] for r in DEFAULT_REGIONS} | {APP_REGION[0]}
        if wanted - known:
            ap.error(f"unknown region(s): {', '.join(sorted(wanted - known))}")
        regions = [r for r in list(DEFAULT_REGIONS) + [APP_REGION] if r[0] in wanted]

    import serial  # pyserial

    out = Path(args.out_dir)
    out.mkdir(parents=True, exist_ok=True)
    summary: list[str] = []

    def log(line: str) -> None:
        print(line)
        summary.append(line)

    port = serial.Serial(
        args.port,
        baudrate=9600,
        bytesize=serial.EIGHTBITS,
        parity=serial.PARITY_EVEN,
        stopbits=serial.STOPBITS_ONE,
        timeout=args.timeout,
    )
    bl = Bootloader(port, verbose=args.verbose)
    try:
        bl.sync()
        info = bl.get()
        log(f"GET: {info.hex(' ')}")
        if len(info) >= 2:
            log(f"  bootloader version 0x{info[0]:02X}, device type 0x{info[1]:02X} ({info[1]})")
        if len(info) > 2:
            log(f"  extra bytes: {info[2:].hex(' ')}")

        seen: dict[bytes, int] = {}
        for name, start, end in regions:
            log(f"{name}: 0x{start:04X}-0x{end:04X}")
            raw, err, repeats = dump_region(bl, start, end, seen, args.chunk)
            if repeats:
                more = " ..." if len(repeats) > 8 else ""
                log(f"  WARNING: {len(repeats)} block(s) repeat data read at another address,"
                    f" probably dummy data: {', '.join(repeats[:8])}{more}")
            if raw:
                stem = f"{name}_{start:04X}-{start + len(raw) - 1:04X}"
                (out / f"{stem}.raw.bin").write_bytes(raw)
                (out / f"{stem}.bin").write_bytes(xor_decode(raw))
                log(f"  read {len(raw)} bytes -> {stem}.bin (+ .raw.bin)")
                if name == "eeprom":
                    for line in describe_eeprom(xor_decode(raw), start):
                        log(line)
                if name == "flash_probe":
                    log(f"  first bytes (decoded): {xor_decode(raw[:16]).hex(' ')}")
                    log("  data here suggests a 32 KB part, unless the bootloader returns"
                        " meaningless bytes for unmapped addresses; compare with the chip marking")
            if err:
                log(f"  {err}")
                if name == "flash_probe" and not raw:
                    log("  a refused/failed read here suggests a 16 KB part (flash ends at 0xBFFF)")

        if args.go:
            bl.go(APP_START)
            log("GO 0x9000 sent: the normal firmware should start")
        else:
            log("done; power-cycle the tester to leave bootloader mode (or rerun with --go)")
    except BootloaderError as e:
        log(f"ERROR: {e}")
        return 1
    finally:
        port.close()
        (out / "summary.txt").write_text("\n".join(summary) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
