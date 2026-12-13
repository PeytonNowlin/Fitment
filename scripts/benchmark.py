"""Generate synthetic ACES catalogs and measure a local Fitment executable.

No real catalog or reference files are read. Run one case per invocation for
unambiguous peak RSS. Unix only. Set --refdb only to a synthetic mini import.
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

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("binary", type=Path)
parser.add_argument("count", type=int)
parser.add_argument("--issue-every", type=int, default=0, help="omit BaseVehicle every N apps")
parser.add_argument("--refdb", type=Path)
args = parser.parse_args()
if args.count <= 0 or args.issue_every < 0:
    parser.error("count must be positive and issue interval must be nonnegative")

with tempfile.TemporaryDirectory(prefix="fitment-benchmark-") as folder:
    catalog = Path(folder) / "synthetic.xml"
    with catalog.open("w", encoding="utf-8") as output:
        output.write('<ACES version="4.2"><Header><Company>Example</Company>'
                     '<TransferDate>2026-01-29</TransferDate></Header>\n')
        for i in range(1, args.count + 1):
            vehicle = '' if args.issue_every and i % args.issue_every == 0 else '<BaseVehicle id="1001"/>'
            output.write(f'<App id="{i}" action="A">{vehicle}<PartType id="500"/>'
                         f'<Position id="1"/><Part>DEMO-{i}</Part></App>\n')
        output.write(f'<Footer><RecordCount>{args.count}</RecordCount></Footer></ACES>\n')
    command = [str(args.binary.resolve()), "validate", str(catalog), "--format", "ndjson"]
    if args.refdb:
        command.extend(["--refdb", str(args.refdb)])
    start = time.perf_counter()
    with (Path(folder) / "results.ndjson").open("w+b") as report:
        run = subprocess.run(command, stdout=report)
        elapsed = time.perf_counter() - start
        peak = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
        report.seek(0)
        count = sum(1 for line in report if json.loads(line).get("rule_id"))
    expected = args.count // args.issue_every if args.issue_every else 0
    if run.returncode != int(expected > 0) or count != expected:
        sys.exit(f"Unexpected results: exit {run.returncode}, {count} findings, expected {expected}")
    print(json.dumps(dict(machine=platform.machine(), system=platform.system(), apps=args.count,
                          xml_bytes=catalog.stat().st_size, findings=count,
                          mode="Enhanced" if args.refdb else "Basic", seconds=round(elapsed, 3),
                          peak_mib=round(peak / (1048576 if sys.platform == "darwin" else 1024), 1))))
