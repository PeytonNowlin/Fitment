# Fitment

**Check automotive fitment catalogs on your own computer.** Find incomplete ACES records, investigate overlapping applications and send a supplier a short explanation of what needs to change.

[Desktop guide](docs/desktop.md) · [CLI and rules](docs/cli.md) · [Reference data](docs/refdb.md) · [Roadmap](docs/roadmap.md) · [Contributing](CONTRIBUTING.md)

![Fitment desktop preview with a choice of opening an XML file or trying the built-in sample, and Basic mode selected](docs/images/check-catalog.png)

*Desktop preview · The app and command line share a Rust engine. You can run Basic checks offline without reference downloads.*

## Try it with two applications

An **application** links a part to a vehicle. The [example catalog](fixtures/examples/brake-pads.xml) has two applications. One is missing its vehicle. The [corrected file](fixtures/examples/brake-pads-corrected.xml) supplies it. Both files contain invented data, so you can try the workflow without an account or reference downloads.

### In the desktop app

1. [Build and open Fitment](docs/desktop.md#build-the-app), keep **Basic** selected and choose **Try a sample**.
2. The first issue opens automatically. **Copy issue** gives you the affected part, application, reason and next step. Use **Export → Save CSV** for the whole report.
3. Choose **Check corrected sample**. One issue is resolved, and you can still inspect the original finding.

![The missing vehicle issue for part BP-205 shows application 17, the XML line and a suggested fix](docs/images/review-issue.png)

After the sample, drop your own XML file onto **Check catalog**. Fitment reads the original without changing it. Use **Check corrected file** to see resolved, remaining and new issues, or **Compare** to inspect changes to the applications themselves.

### On the command line

Build from source with stable Rust and a C++ toolchain. The first build also compiles DuckDB.

```sh
git clone https://github.com/PeytonNowlin/Fitment.git
cd Fitment
cargo build --locked --release -p fitment-cli
./target/release/fitment validate fixtures/examples/brake-pads.xml
```

Expect one error for **part BP-205, application 17**. The command exits with status 1. A supplier can use those identifiers to find the record in their catalog system.

```sh
./target/release/fitment validate fixtures/examples/brake-pads.xml --format csv > review.csv
./target/release/fitment validate fixtures/examples/brake-pads-corrected.xml
```

The corrected sample exits with status 0. A clean Basic check still leaves vehicle, part and qualifier IDs unverified.

## Choose the checks you need

| Mode | What you provide | What Fitment checks |
| --- | --- | --- |
| **Basic** · default | One ACES XML file | Required fields, record counts, duplicate applications, possible overlaps and differences in notes or quantities (FIT001–004) |
| **Enhanced** | XML and a complete local reference set | Basic checks plus supported vehicle combinations, part types, positions and qualifier IDs (FIT005–008) |

Basic never opens a reference database. Enhanced requires your own authorized **VCdb**, **PCdb** and **Qdb** data. Drop the three ASCII ZIPs into **Reference data** or choose their extracted folders. Fitment stops if the set is unavailable or incomplete. [Set up local reference data](docs/refdb.md) and check the release dates before treating a missing ID as a catalog error.

Enhanced checks whether options belong together. For example, a body style and door count can each be valid while the pair is wrong. [See which vehicle options are checked](docs/refdb.md#vcdb).

Fitment targets a [documented subset of ACES 4.2](docs/cli.md#rule-ids). It can read 4.0 and 4.1 with a warning. An overlap calls for review because qualifiers can describe different vehicles. Passing these checks does not certify full schema compliance or physical compatibility.

## Use Fitment in a workflow

```sh
# Check a file with the local reference set and retain a structured report.
fitment validate catalog.xml --mode enhanced --refdb data.duckdb --format json --summary --progress > report.json

# Compare two exports, including repeated vehicle and position combinations.
fitment diff previous.xml current.xml
```

Install the command on your PATH with `cargo install --locked --path crates/fitment-cli`. `--progress` shows the current stage and application count while keeping the report ready for other tools. [CLI options](docs/cli.md) include severity thresholds, rule exclusions and a structural preflight.

| Audience | Format | Contents |
| --- | --- | --- |
| Catalog editor | Human | Findings and a summary of the checks run |
| Supplier | CSV | Affected records, suggested action, owner and coverage, without local paths or raw XML |
| Integration | JSON or NDJSON | Structured findings with diagnostic locations and coverage |
| Existing integrations | [Legacy SARIF](docs/sarif.md) | Fitment-specific fields. Strict SARIF 2.1.0 readers may reject this export. |

Diagnostic reports can contain paths and catalog identifiers. Review any report before sharing it. Fitment includes only synthetic test data and does not distribute Auto Care reference records.

## Large catalogs

A million synthetic applications took **1.01 seconds** in Basic with **168 MiB** peak memory on an Apple M4. This is the median time from three warm CLI runs. Real catalogs vary with the number of variants and findings. [See the workloads, measurements and reproduction steps](docs/performance.md).

## Develop and contribute

Run `cargo run -p xtask -- check` for formatting, Clippy and the engine and CLI tests. Follow the [desktop guide](docs/desktop.md) for separate frontend and native checks. See the [architecture](docs/architecture.md) for how the crates fit together and the [roadmap](docs/roadmap.md) for release criteria.

[Report a problem](https://github.com/PeytonNowlin/Fitment/issues/new/choose) with the version, validation mode, rule ID and a small invented example. Keep customer exports, reference downloads and identifying screenshots out of public issues.

Fitment is an independent project under the [MIT License](LICENSE). ACES, VCdb, PCdb and Qdb are maintained by the Auto Care Association. The association does not endorse this project.
