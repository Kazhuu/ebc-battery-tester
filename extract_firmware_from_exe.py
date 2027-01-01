#!/usr/bin/env python3
"""
Extract EBC device firmware binaries from the ZKETECH Windows software.

The exe embeds one firmware blob per supported device type as a PE CUSTOM resource.
The blobs are STM8 application images, XOR-ed with 0x45, written to the device
starting at address 0x9000.  STM8 flash starts at 0x8000; the first 4 KB
(0x8000-0x8FFF) is the vendor bootloader, which removes the XOR while writing.
Resource ID matches the device type byte returned by the bootloader's GET command
(e.g. ID 9 = 0x09 = EBC-A20), at least for IDs below 256.

Usage:
    python3 extract_firmware_from_exe.py [eb.exe] [output_dir]

Outputs two files per resource (output_dir is created if needed):
    firmware_id<N>_<model>.bin      plain STM8 code (XOR removed), load at 0x9000;
                                    this is the one for Ghidra / disassemblers
    firmware_id<N>_<model>.xor.bin  exactly as stored in the exe (XOR-ed), the form
                                    the bootloader expects on the wire
The model name is read from the startup text inside the image when present,
otherwise taken from DEVICE_NAMES.
"""

import re
import struct
import sys
from pathlib import Path

# Device type codes (bootloader GET response byte 3, resource ID).
# Names come from the startup text inside each image; all of them also appear
# in eb.exe's own list of model names.  Images 0x10F, 0x187 and 0x188 contain no
# text (only font bitmaps), so their model is unknown.
DEVICE_NAMES: dict[int, str] = {
    0x06: "EBC-A10H",
    0x09: "EBC-A20",
    0x24: "EBC-A01",
    0x33: "EBC-A05+",
    0x65: "EBC-A40L",
    0xBF: "EBD-A20H",
    0xE7: "EBD-B10H-72V",
    0x10F: "unknown_0x10F",
    0x11B: "EBC-B20H-72V",
    0x11C: "EBC-B20H-108V",
    0x187: "unknown_0x187",
    0x188: "unknown_0x188",
}

FLASH_BASE = 0x00009000  # application start address (after the 4 KB bootloader at 0x8000)
XOR_KEY = 0x45  # update images are stored and transferred XOR-ed with this byte

# Startup screen text: "<model padded to 16>\0 ZKETECH V3.0.3 \0"
_MODEL_RE = re.compile(rb"\s*(EB[CD]-[A-Z0-9+\-]+)\s*\x00 ZKETECH")


def xor_decode(data: bytes) -> bytes:
    """Remove (or apply) the 0x45 XOR; the operation is its own inverse."""
    return bytes(b ^ XOR_KEY for b in data)


def detect_model(payload: bytes) -> str | None:
    """Return the model name from the image's startup text, if it has one."""
    m = _MODEL_RE.search(xor_decode(payload))
    return m.group(1).decode("ascii") if m else None


# ---------------------------------------------------------------------------
# Minimal PE parser
# ---------------------------------------------------------------------------


def rva_to_file_offset(rva: int, sections: list[tuple[int, int, int, int]]) -> int:
    """Convert a Relative Virtual Address to a raw file offset using the section table.
    sections is a list of (virt_addr, virt_size, raw_offset, raw_size).
    """
    for va, vsz, raw, rsz in sections:
        if va <= rva < va + max(vsz, rsz):
            return raw + (rva - va)
    raise ValueError(f"RVA 0x{rva:08X} not found in any section")


def parse_resource_directory(
    data: bytes,
    rsrc_file_off: int,
    rsrc_rva: int,
    dir_offset: int,
    level: int,
    type_id: int | None,
    name_id: int | None,
) -> list[tuple[int, int, int, int]]:
    """Recursively walk the PE resource directory tree.

    PE resource trees have three levels:
      0 — type  (e.g. 0x0804 for custom resources)
      1 — name/ID  (the ID we care about: 6, 9, 36 …)
      2 — language  (leaf)

    Returns a list of (type_id, name_id, data_rva, data_size) for every leaf.
    """
    results = []
    base = rsrc_file_off + dir_offset
    named_count, id_count = struct.unpack_from("<HH", data, base + 12)

    for i in range(named_count + id_count):
        entry_off = base + 16 + i * 8
        name_or_id, offset_or_data = struct.unpack_from("<II", data, entry_off)

        is_named = bool(name_or_id & 0x80000000)
        entry_id = name_or_id & 0x7FFFFFFF
        is_subdir = bool(offset_or_data & 0x80000000)
        child_off = offset_or_data & 0x7FFFFFFF

        if is_subdir:
            if level == 0:
                # This entry IS the type; record it and descend
                next_type = None if is_named else entry_id
                results.extend(
                    parse_resource_directory(
                        data, rsrc_file_off, rsrc_rva, child_off, 1, next_type, None
                    )
                )
            elif level == 1:
                # This entry IS the name/ID we want; record it and descend
                next_name = None if is_named else entry_id
                results.extend(
                    parse_resource_directory(
                        data, rsrc_file_off, rsrc_rva, child_off, 2, type_id, next_name
                    )
                )
            else:
                results.extend(
                    parse_resource_directory(
                        data,
                        rsrc_file_off,
                        rsrc_rva,
                        child_off,
                        level + 1,
                        type_id,
                        name_id,
                    )
                )
        else:
            # Leaf: IMAGE_RESOURCE_DATA_ENTRY (offset to RVA + size)
            leaf = rsrc_file_off + child_off
            data_rva, data_size = struct.unpack_from("<II", data, leaf)
            results.append((type_id, name_id, data_rva, data_size))

    return results


def extract_resources(exe_path: str) -> list[tuple[int, bytes]]:
    """Parse the PE file and return all CUSTOM (non-standard-type) resources
    as a list of (resource_id, raw_bytes) pairs."""
    with open(exe_path, "rb") as f:
        exe = f.read()

    # DOS header → PE offset
    if exe[:2] != b"MZ":
        raise ValueError("Not a PE file (missing MZ signature)")
    pe_offset = struct.unpack_from("<I", exe, 0x3C)[0]
    if exe[pe_offset : pe_offset + 4] != b"PE\0\0":
        raise ValueError("PE signature not found")

    # COFF file header
    coff = pe_offset + 4
    num_sections = struct.unpack_from("<H", exe, coff + 2)[0]
    opt_hdr_size = struct.unpack_from("<H", exe, coff + 16)[0]

    # Optional header
    opt = coff + 20
    pe_magic = struct.unpack_from("<H", exe, opt)[0]
    if pe_magic == 0x10B:  # PE32
        data_dir_offset = opt + 96
    elif pe_magic == 0x20B:  # PE32+
        data_dir_offset = opt + 112
    else:
        raise ValueError(f"Unknown PE magic 0x{pe_magic:04X}")

    # Resource directory entry (index 2)
    rsrc_rva, rsrc_size = struct.unpack_from("<II", exe, data_dir_offset + 2 * 8)
    if rsrc_rva == 0:
        raise ValueError("No resource section found")

    # Section headers
    section_table = opt + opt_hdr_size
    sections = []
    for i in range(num_sections):
        sh = section_table + i * 40
        virt_size = struct.unpack_from("<I", exe, sh + 16)[0]
        virt_addr = struct.unpack_from("<I", exe, sh + 12)[0]
        raw_size = struct.unpack_from("<I", exe, sh + 16)[0]
        raw_off = struct.unpack_from("<I", exe, sh + 20)[0]
        sections.append((virt_addr, virt_size, raw_off, raw_size))

    rsrc_file_off = rva_to_file_offset(rsrc_rva, sections)

    # Walk the resource tree.
    # Standard Windows resource types are IDs 1–24.  Firmware blobs are stored
    # under a CUSTOM type (numeric ID > 24).  We collect all leaves and filter
    # to those whose type_id is non-standard.
    all_leaves = parse_resource_directory(
        exe, rsrc_file_off, rsrc_rva, 0, 0, None, None
    )

    # Named type string (tid=None) → VB6 custom resource → firmware blob.
    # Numeric type IDs 1–24 are standard Windows resources; skip them.
    standard_types = set(range(1, 25))
    custom = [
        (nid, rva, sz)
        for tid, nid, rva, sz in all_leaves
        if (tid is None or tid not in standard_types) and nid is not None
    ]

    results = []
    for name_id, data_rva, data_size in custom:
        file_off = rva_to_file_offset(data_rva, sections)
        payload = exe[file_off : file_off + data_size]
        results.append((name_id, payload))

    return results


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------


def main() -> None:
    exe_path = sys.argv[1] if len(sys.argv) > 1 else "eb.exe"
    out_dir = Path(sys.argv[2]) if len(sys.argv) > 2 else Path(".")

    print(f"Parsing {exe_path} ...")
    resources = extract_resources(exe_path)

    if not resources:
        print("No CUSTOM resources found.")
        sys.exit(1)

    out_dir.mkdir(parents=True, exist_ok=True)
    print(f"Found {len(resources)} firmware resource(s):\n")
    print(f"  {'ID':>6}  {'Device':20}  {'Size':>8}  Output files")
    print(f"  {'──':>6}  {'──────':20}  {'────':>8}  ────────────")

    for res_id, payload in sorted(resources):
        device = detect_model(payload) or DEVICE_NAMES.get(res_id, f"unknown_0x{res_id:X}")
        stem = f"firmware_id{res_id}_{device}"
        (out_dir / f"{stem}.bin").write_bytes(xor_decode(payload))
        (out_dir / f"{stem}.xor.bin").write_bytes(payload)
        print(f"  {res_id:>6}  {device:20}  {len(payload):>8}  {stem}.bin + .xor.bin")

    print(
        f"\nFlash base address: 0x{FLASH_BASE:08X} (after the 4 KB bootloader at 0x8000)"
    )
    print("  *.bin      plain STM8 code (XOR removed)")
    print(f"  *.xor.bin  as stored in eb.exe and sent to the bootloader (XOR 0x{XOR_KEY:02X})")
    print("Use extract_firmware.py on an update pcap to verify a specific device.")


if __name__ == "__main__":
    main()
