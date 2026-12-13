"""Measure one synthetic Fitment catalog in a fresh process on macOS or Linux.

Use a release executable. The optional reference set must be a synthetic mini
import. The script never reads a customer catalog or writes to the repository.
"""
import argparse
import json
import platform
import resource
import subprocess
import sys
import tempfile
import time
from pathlib import Path


def generate(catalog, args):
    """One application per line, so every expected finding has a known location."""
    options = ""
    if args.detailed:
        options = ('<SubModel id="5"/><EngineBase id="200"/><Transmission id="300"/>'
                   '<Qual id="10"><text>Example</text></Qual><Qty>1</Qty>')
    with catalog.open("w", encoding="utf-8") as out:
        out.write('<ACES version="4.2"><Header><Company>Example</Company>'
                  '<TransferDate>2026-01-29</TransferDate></Header>\n')
        for i in range(1, args.count + 1):
            missing = args.issue_every and i % args.issue_every == 0
            vehicle = '' if missing else '<BaseVehicle id="1001"/>'
            out.write(f'<App id="{i}" action="A">{vehicle}{options}<PartType id="500"/>'
                      f'<Position id="1"/><Part>DEMO-{i}</Part></App>\n')
        out.write(f'<Footer><RecordCount>{args.count}</RecordCount></Footer></ACES>\n')


def measure(catalog, args, report):
    cmd = [str(args.binary.resolve()), "validate", str(catalog), "--format", "ndjson"]
    if args.refdb:
        cmd.extend(["--refdb", str(args.refdb)])
    if args.progress:
        cmd.append("--progress")
    first = checking = None
    diagnostics = []
    start = time.perf_counter()
    with subprocess.Popen(cmd, stdout=report, stderr=subprocess.PIPE, text=True) as run:
        for line in run.stderr:
            if line.startswith("Preparing") and first is None:
                first = time.perf_counter() - start
            if line.startswith("Checking") and checking is None:
                checking = time.perf_counter() - start
            diagnostics.append(line)
        status = run.wait()
    elapsed = time.perf_counter() - start
    peak = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    expected = args.count // args.issue_every if args.issue_every else 0
    if status != int(expected > 0) or (args.progress and (first is None or checking is None)):
        sys.exit(f"Unexpected exit or missing progress ({status}): {''.join(diagnostics)[-2000:]}")
    mode = "enhanced" if args.refdb else "basic"
    report.seek(0)
    count = 0
    for count, line in enumerate(report, 1):
        row = json.loads(line)
        number = count * args.issue_every
        loc = row["location"]
        if (row["rule_id"] != "FIT001" or row["severity"] != "error"
                or row["coverage"]["mode"] != mode or loc["app_id"] != str(number)
                or loc["line"] != number + 1 or row["details"]["part"] != f"DEMO-{number}"):
            sys.exit(f"Unexpected finding or location at row {count}")
    if count != expected:
        sys.exit(f"Received {count} findings, expected {expected}")

    return dict(machine=platform.machine(), system=platform.system(), apps=args.count,
                detailed=args.detailed, xml_bytes=catalog.stat().st_size, findings=count,
                mode=mode.capitalize(), seconds=round(elapsed, 4),
                feedback_ms=round(1000 * first, 2) if first is not None else None,
                checking_ms=round(1000 * checking, 2) if checking is not None else None,
                peak_mib=round(peak / (1048576 if sys.platform == "darwin" else 1024), 1))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("count", type=int)
    parser.add_argument("--issue-every", type=int, default=0, help="omit BaseVehicle every N apps")
    parser.add_argument("--refdb", type=Path, help="path to a synthetic mini import")
    parser.add_argument("--detailed", action="store_true", help="add options, a qualifier and quantity")
    parser.add_argument("--no-progress", dest="progress", action="store_false",
                        help="compare against older builds without --progress")
    args = parser.parse_args()
    if args.count <= 0 or args.issue_every < 0:
        parser.error("count must be positive and issue interval must be nonnegative")

    with tempfile.TemporaryDirectory(prefix="fitment-benchmark-") as folder:
        catalog = Path(folder) / "synthetic.xml"
        generate(catalog, args)
        with (Path(folder) / "results.ndjson").open("w+b") as report:
            print(json.dumps(measure(catalog, args, report)))


if __name__ == "__main__":
    main()
