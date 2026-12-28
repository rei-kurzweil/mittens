#!/usr/bin/env python3
"""Recover usable avatar morphs from this Flandre Scarlet export.

Usage: python3 tools/models/repair_flandre_glb.py original.glb output.glb
The original must be kept separately. Geometry, skinning, and materials are
copied as exported. Only the morph accessors and defaults are replaced.
"""

import argparse
import json
import struct
from pathlib import Path


def read_glb(path):
    data = path.read_bytes()
    magic, version, size, json_size, json_type = struct.unpack_from("<4sIII4s", data)
    if (magic, version, size, json_type) != (b"glTF", 2, len(data), b"JSON"):
        raise ValueError("expected a GLB 2.0 file")
    offset = 20 + json_size
    bin_size, bin_type = struct.unpack_from("<I4s", data, offset)
    if bin_type != b"BIN\0" or offset + 8 + bin_size != size:
        raise ValueError("expected one binary chunk")
    return json.loads(data[20:offset]), bytearray(data[offset + 8:])


def positions(document, binary, target):
    accessor = document["accessors"][target["POSITION"]]
    count = accessor["count"]
    if accessor["type"] != "VEC3" or accessor["componentType"] != 5126:
        raise ValueError("unexpected Flandre morph accessor layout")

    def view_bytes(entry):
        view = document["bufferViews"][entry["bufferView"]]
        offset = view.get("byteOffset", 0) + entry.get("byteOffset", 0)
        return memoryview(binary)[offset:view.get("byteOffset", 0) + view["byteLength"]]

    if "bufferView" in accessor:
        return list(struct.iter_unpack("<3f", view_bytes(accessor)))

    result = [(0.0, 0.0, 0.0)] * count
    sparse = accessor.get("sparse")
    if sparse is None:
        return result
    index_type = {5121: "B", 5123: "H", 5125: "I"}[sparse["indices"]["componentType"]]
    indices = struct.iter_unpack("<" + index_type, view_bytes(sparse["indices"]))
    values = struct.iter_unpack("<3f", view_bytes(sparse["values"]))
    for (index,), position in zip(indices, values, strict=True):
        result[index] = position
    return result


def add_positions(document, binary, positions):
    start = len(binary)
    for position in positions:
        binary.extend(struct.pack("<3f", *position))
    view = len(document["bufferViews"])
    document["bufferViews"].append({
        "buffer": 0, "byteOffset": start, "byteLength": len(binary) - start,
    })
    index = len(document["accessors"])
    document["accessors"].append({
        "bufferView": view, "componentType": 5126, "type": "VEC3", "count": len(positions),
        "min": [min(axis) for axis in zip(*positions)],
        "max": [max(axis) for axis in zip(*positions)],
    })
    return {"POSITION": index}


def recover_morphs(document, binary):
    mesh, = document["meshes"]
    names = mesh["extras"]["targetNames"]
    if mesh["name"] != "Flandre Scarlet" or len(names) != 57 or mesh["weights"] != [1] * 57:
        raise ValueError("expected the original Flandre export with 57 active morphs")
    right, blink, mouth = (names.index(name) for name in ("ウィンク２", "まばたき", "あ"))

    for primitive in mesh["primitives"]:
        targets = primitive["targets"]
        material = document["materials"][primitive["material"]]["name"]
        has_mouth = material in {"顔", "口内", "舌", "歯"}
        last = mouth if has_mouth else right
        exported = [positions(document, binary, target) for target in targets[:last + 1]]

        def recover(index):
            # Each exported target includes the sum of all preceding exported deltas.
            return [
                tuple(axis[-1] - sum(axis[:-1]) for axis in zip(*vertex))
                for vertex in zip(*exported[:index + 1], strict=True)
            ]

        closed = recover(blink)
        # This source wink closes the eye on the rig's negative-X (right) side.
        right_closed = recover(right)
        left_closed = [tuple(a - b for a, b in zip(both, one))
                       for both, one in zip(closed, right_closed, strict=True)]
        # Restrict the mouth target to the mouth and face primitives.
        mouth_open = recover(mouth) if has_mouth else [(0.0, 0.0, 0.0)] * len(closed)
        # The normal deltas in this export also accumulate unrelated changes.
        # Keep bind normals with the recovered position morphs.
        primitive["targets"] = [
            add_positions(document, binary, p) for p in (left_closed, right_closed, mouth_open)
        ]

    mesh["extras"]["targetNames"] = ["ウィンク２", "ｳｨﾝｸ２右", "あ"]
    mesh["weights"] = [0.0] * 3


def pack_live_data(document, binary):
    """Drop the corrupt and unused accessors and their binary data."""
    old_accessors, document["accessors"] = document["accessors"], []
    old_views, document["bufferViews"] = document["bufferViews"], []
    output = bytearray()
    views = {}
    accessors = {}

    def remap_view(entry):
        old_index = entry["bufferView"]
        if old_index not in views:
            view = old_views[old_index]
            start = view.get("byteOffset", 0)
            views[old_index] = len(document["bufferViews"])
            document["bufferViews"].append({**view, "byteOffset": len(output)})
            output.extend(binary[start:start + view["byteLength"]])
            output.extend(b"\0" * (-len(output) % 4))
        entry["bufferView"] = views[old_index]

    def remap_accessor(index):
        if index not in accessors:
            accessor = old_accessors[index]
            if "bufferView" in accessor:
                remap_view(accessor)
            if "sparse" in accessor:
                remap_view(accessor["sparse"]["indices"])
                remap_view(accessor["sparse"]["values"])
            accessors[index] = len(document["accessors"])
            document["accessors"].append(accessor)
        return accessors[index]

    for primitive in document["meshes"][0]["primitives"]:
        primitive["indices"] = remap_accessor(primitive["indices"])
        for attributes in [primitive["attributes"], *primitive["targets"]]:
            for attribute, index in attributes.items():
                attributes[attribute] = remap_accessor(index)
    for skin in document["skins"]:
        skin["inverseBindMatrices"] = remap_accessor(skin["inverseBindMatrices"])
    for image in document["images"]:
        remap_view(image)
    document["buffers"][0]["byteLength"] = len(output)
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    document, binary = read_glb(args.original)
    if document.get("extensionsUsed") or document.get("animations") or len(document["buffers"]) != 1:
        raise ValueError("expected this export's single buffer and no extensions or animations")
    recover_morphs(document, binary)
    binary = pack_live_data(document, binary)
    encoded = json.dumps(document, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    encoded += b" " * (-len(encoded) % 4)
    with args.output.open("xb") as file:
        file.write(struct.pack("<4sIII4s", b"glTF", 2, 28 + len(encoded) + len(binary), len(encoded), b"JSON"))
        file.write(encoded)
        file.write(struct.pack("<I4s", len(binary), b"BIN\0"))
        file.write(binary)


if __name__ == "__main__":
    main()
