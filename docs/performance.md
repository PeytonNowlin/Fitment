# Large catalogs

Fitment reads the XML in batches, keeps a catalog-wide index for overlap checks and writes reports after validation succeeds. The desktop requests one page of findings at a time. Both use the same Rust checks. Use **Cancel** to discard an in-progress desktop check, or run the CLI with `--progress` to see the stages on standard error.

## Measurements

Recorded on 13 December 2026 (UTC) at [`677fb6f`](https://github.com/PeytonNowlin/Fitment/commit/677fb6f808d49b40e895cbf982b83c4881786dce) with Rust 1.95.0, the locked release profile, an Apple M4 (10 CPU cores), 16 GiB RAM and macOS 27.0.1. All inputs were generated locally. [Raw measurements](benchmarks/m4-677fb6f.jsonl) include a warm-up pass followed by three measured passes. Each invocation starts a fresh process.

| Mode | Applications | Findings | XML MiB | First progress ms | Checking ms | Total seconds | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Basic | 1,000 | 0 | 0.1 | 9.68 | 10.49 | 0.0111 | 9.1 |
| Basic | 100,000 | 0 | 11.3 | 9.75 | 11.55 | 0.0952 | 24.0 |
| Basic | 100,000 | 50,000 | 10.2 | 9.85 | 11.76 | 0.1343 | 70.2 |
| Basic | 1,000,000 | 0 | 115.2 | 9.72 | 11.56 | 1.0124 | 167.8 |
| Enhanced | 1,000 | 0 | 0.2 | 13.39 | 21.57 | 0.0231 | 32.4 |
| Enhanced | 100,000 | 0 | 22.5 | 13.63 | 22.03 | 0.2156 | 46.5 |
| Enhanced | 100,000 | 50,000 | 21.3 | 13.51 | 21.97 | 0.2609 | 91.8 |
| Enhanced | 1,000,000 | 0 | 226.8 | 13.66 | 22.23 | 2.0898 | 190.0 |

Times are medians over the three measured passes. Memory is the largest observed peak resident size of the CLI child process in those passes. **First progress** measures from launch to the first `Preparing` line. **Checking** measures to the first batch update. The very first launch took 358 ms to report progress. **Total** includes startup, reference loading, validation, sorting, NDJSON output to a local file and exit. It excludes generating the catalog and verifying the report. These measurements do not cover rendering, installation or import time.

- **Basic** uses FIT001–004. Each record has a unique part number, a base vehicle, part type and position. For the error case every second application omits its base vehicle.
- **Enhanced** uses FIT001–008. It also checks submodel, engine, transmission and qualifier IDs. Records include quantity and qualifier text. All three datasets come from [the synthetic mini fixtures](../fixtures/refdb-mini) at the same commit. They have no release dates. A full reference set will require additional loading time and memory.
- Each issue-heavy run checks the exit status and every expected finding's rule, severity, mode, part number, application ID, order and line. A separate [regression test](../crates/fitment-core/tests/accuracy.rs) compares source locations and findings across batch boundaries.

## Working budgets

On this machine, use 100 ms to first progress after warm-up, 2 seconds and 256 MiB for the million-record Basic case, and 4 seconds and 320 MiB for the million-record Enhanced mini case as regression thresholds. Allow 1 second and 160 MiB for either 50,000-finding case. These are engineering targets for the workloads above. Agree on representative catalogs and run separate desktop and full-size reference checks before setting release guarantees.

Many distinct qualifiers or notes, many variants for one part, and large numbers of findings can cost more. Fitment keeps findings and comparison indexes in memory. `--fail-fast` uses a full structural preflight, and the separate file comparison reads both documents in full.

## Reproduce on macOS or Linux

Run from the repository root with Python 3 and Rust installed. The database below contains only the synthetic mini data. Use a fresh temporary directory to keep it separate from your own reference set.

```sh
cargo build --locked --release -p fitment-cli
bin=target/release/fitment
scratch=$(mktemp -d)
db="$scratch/mini.duckdb"
for name in vcdb pcdb qdb
do
  "$bin" "import-$name" "fixtures/refdb-mini/$name" --to "$db"
done

for pass in 1 2 3 4
do
  python3 scripts/benchmark.py "$bin" 1000
  python3 scripts/benchmark.py "$bin" 100000
  python3 scripts/benchmark.py "$bin" 100000 --issue-every 2
  python3 scripts/benchmark.py "$bin" 1000000
  python3 scripts/benchmark.py "$bin" 1000 --detailed --refdb "$db"
  python3 scripts/benchmark.py "$bin" 100000 --detailed --refdb "$db"
  python3 scripts/benchmark.py "$bin" 100000 --detailed --refdb "$db" --issue-every 2
  python3 scripts/benchmark.py "$bin" 1000000 --detailed --refdb "$db"
done > "$scratch/results.jsonl"
```

The script removes its generated XML and report after each process. Keep or remove the temporary directory containing the database and results when finished.
