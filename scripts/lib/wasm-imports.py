"""Says what a wasm module imports, and nothing for a module that imports nothing; used
by scripts/build_wasm.sh and scripts/check_wasm.sh for the live worklet's module, which an audio
worklet instantiates with nothing to give it.

    python3 -I scripts/lib/wasm-imports.py MODULE.wasm
"""

import sys

IMPORT_SECTION = 2
MAGIC = b"\0asm\x01\0\0\0"


def number(module, place):
    """The unsigned LEB128 number at `place`, and the place after it."""
    value = shift = 0
    while True:
        byte = module[place]
        value |= (byte & 0x7F) << shift
        place += 1
        shift += 7
        if byte < 0x80:
            return value, place


def name(module, place):
    length, place = number(module, place)
    return module[place : place + length].decode("utf-8", "replace"), place + length


def imported_by(module):
    if module[: len(MAGIC)] != MAGIC:
        sys.exit("wasm-imports: not a wasm module")
    place = len(MAGIC)
    while place < len(module):
        section = module[place]
        length, place = number(module, place + 1)
        if section == IMPORT_SECTION:
            count, inside = number(module, place)
            if count:
                # What follows each pair of names differs by kind; the first says enough.
                from_module, inside = name(module, inside)
                imported, _ = name(module, inside)
                return f"{count} in all, the first {from_module}.{imported}"
        place += length
    return None


with open(sys.argv[1], "rb") as file:
    said = imported_by(file.read())
if said:
    print(said)
