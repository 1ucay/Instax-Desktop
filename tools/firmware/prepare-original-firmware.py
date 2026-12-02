#!/usr/bin/env python3
"""Build a local firmware sidecar from separately obtained, matching original packages.
No network access, device connection, firmware modification, or flashing.
Use only files you are authorized to use. Manufacturer binaries are not included.
"""
import argparse, hashlib, io, json, os, zipfile
from pathlib import Path, PurePosixPath
MAX_MEMBER = 32 * 1024**2
MAX_SPLIT = 512 * 1024**2

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("packages", type=Path, help="directory with the original packages named in the manifest")
    parser.add_argument("--manifest", type=Path, default=Path(__file__).with_name("manifest.json"))
    parser.add_argument("--output", type=Path, required=True, help="destination firmware.zip (next to the EXE, in firmware/)")
    args = parser.parse_args()
    pinned = args.manifest.read_bytes()
    manifest = json.loads(pinned)
    if manifest["schema_version"] != 1 or manifest["flash_supported"]:
        raise ValueError("Unexpected manifest")
    payloads = {}
    from contextlib import ExitStack
    with ExitStack() as stack:
        archives = {}
        for entry in manifest["files"]:
            source, *members = entry["source"].split("!")
            if Path(source).name != source or not members or not 0 < entry["bytes"] <= MAX_MEMBER:
                raise ValueError("Invalid source or size in manifest")
            if source not in archives:
                path = args.packages / source
                archives[source] = stack.enter_context(zipfile.ZipFile(path))
            current = archives[source]
            prefix = source
            for member in members[:-1]:
                prefix += "!" + member
                if prefix not in archives:
                    info = current.getinfo(member)
                    if info.file_size > MAX_SPLIT: raise ValueError("Split too large")
                    archives[prefix] = stack.enter_context(zipfile.ZipFile(io.BytesIO(current.read(info))))
                current = archives[prefix]
            info = current.getinfo(members[-1])
            if info.file_size != entry["bytes"]: raise ValueError("Unexpected asset size")
            raw = current.read(info)
            if hashlib.sha256(raw).hexdigest() != entry["sha256"]: raise ValueError("Hash mismatch: " + entry["path"])
            path = PurePosixPath(entry["path"])
            if path.is_absolute() or ".." in path.parts or entry["path"] in payloads: raise ValueError("Invalid or duplicate output path")
            payloads[entry["path"]] = raw
    args.output.parent.mkdir(parents=True, exist_ok=True)
    if args.output.exists(): raise FileExistsError("Output already exists; choose a different path")
    temporary = args.output.with_name(args.output.name + ".tmp")
    with zipfile.ZipFile(temporary, "x", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as output:
        for name, raw in [("manifest.json", pinned), *payloads.items()]:
            info = zipfile.ZipInfo(name, date_time=(1980,1,1,0,0,0))
            info.compress_type = zipfile.ZIP_DEFLATED
            output.writestr(info, raw)
    with zipfile.ZipFile(temporary) as check:
        if check.testzip() is not None or check.read("manifest.json") != pinned: raise ValueError("ZIP verification failed")
        for path, data in payloads.items():
            if check.read(path) != data: raise ValueError("ZIP verification failed")
    os.replace(temporary,args.output)
    print(f"Verified {len(payloads)} original, unchanged firmware payloads against the pinned SHA-256 manifest.")
if __name__ == "__main__":
    main()
