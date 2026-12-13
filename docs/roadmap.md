# Fitment development roadmap

Keep the existing Rust engine, shared CLI and desktop validation logic, and Tauri/Svelte desktop app. Make the desktop app usable by someone who receives a catalog but has never seen ACES XML.

**Proposed 1.0 usability target** — At least four of five first-time users can install Fitment, check a small sample, explain what was checked, and share the right finding within five minutes without coaching. Every participant must recognize when reference checks were skipped. Measure large-file processing separately.

## Two validation modes

| Mode | User supplies | Checks |
| --- | --- | --- |
| Basic (default) | ACES XML only | FIT001–004. Never open, create or query a reference database, even if one is configured. |
| Enhanced (explicit choice) | ACES XML and a complete local set of the user's own VCdb, PCdb and Qdb data | Basic checks plus FIT005–008. All three datasets must pass setup checks before a run. |

Enforce the same rule in the shared engine for desktop and CLI. A saved path or empty database never qualifies. If Enhanced is unavailable, explain what needs attention and offer **Run Basic instead**. Never silently change modes or run a partial Enhanced check. Label results and exports with the mode and actual coverage, including skipped checks.

Keep the product and reference data separate. Use only synthetic examples in builds, demos and tests. Do not bundle, download on the user's behalf, upload or redistribute Auto Care data or derived lookup tables. Keep imports on the user's device. Reports can identify issues in the user's catalog without copying reference records. Review applicable license terms before releasing Enhanced, including local storage and report contents.

### Proposed Enhanced setup

1. Select **Set up Enhanced**. Explain that users supply their own authorized Auto Care downloads. No database path or Auto Care credentials required.
2. Drop all three ASCII ZIP downloads together or choose them in one file picker. Also accept extracted folders. Identify datasets by contents and show three rows labeled Vehicles (VCdb), Parts (PCdb) and Qualifiers (Qdb).
3. Show each row's release date when verifiable, readiness and a **Replace** action. Keep valid selections while correcting a missing, duplicate, unreadable or incomplete dataset. For example, “2 of 3 ready. Add your Qualifiers (Qdb) download.”
4. Enable **Import and use Enhanced** only after all three inputs pass checks. Validate required tables and usable rows locally before activating the complete set. Preserve the previous complete set if an update fails. Never substitute it silently.
5. Reuse the saved set on later Enhanced runs. Compare release dates with the catalog before running and flag unknown or mismatched dates separately from invalid IDs. Let users update individual datasets or disconnect the set without changing the original downloads.

**Acceptance tests** — Basic produces identical findings with no database, a broken database or a complete one. Test every incomplete combination, including three files with a duplicate dataset. None enables Enhanced. A complete set enables Enhanced after import and survives restart. A failed update leaves the previous set usable. Confirm a first-time user can attach the three downloads without extraction instructions or help.

## 0.2 — Make the first check useful

Today the app opens on Settings. Start on **Check a catalog** with three choices. Drop an XML file, choose a file, or try a bundled synthetic sample. Keep Settings and advanced options available.

1. Add two small example files with a known error and its correction. Use the existing missing-base-vehicle case. Keep the user's original file read-only.
2. Show which checks are available before the run. Make Basic independent of reference data and enforce the Enhanced requirements above before offering reference checks.
3. Show the file name, application count, errors, warnings and skipped checks on one result screen. Distinguish a failed or incomplete run from a completed check. Keep warnings visible even when the findings list is filtered.
4. Let users open the first issue, copy a plain-language explanation and check a corrected file. Clear stale results when switching files.

**Example result**

> One application is missing a vehicle. Open application 17 in your catalog system, select the intended vehicle, then export the file again.
>
> Vehicle, part and qualifier IDs were not checked because you ran Basic.

**Ready when** a new user can complete that loop offline without opening Settings, reading XML or entering a database path. Verify both examples in the CLI and desktop app. Verify malformed XML never appears as a clean result.

## 0.3 — Make results trustworthy

- Publish a [coverage table](cli.md) for FIT001 through FIT008. Document the ACES 4.2 subset and the limits of reading 4.0 and 4.1. Distinguish the input version from the rules version in reports.
- Start with paired synthetic cases for exact duplicates, different engines, different positions, mutually exclusive qualifiers and broad versus narrow applications. Review expected outcomes with a catalog specialist before changing the rules.
- Separate exact duplicates, possible overlaps and confirmed conflicts. Show both affected records. Preserve stable rule IDs and document any severity changes.
- Deliver the guided Enhanced setup and acceptance tests above.

**Ready when** each rule has a positive case and a nearby valid counterexample. Missing data never produces a flood of invalid-ID errors. The CLI and desktop agree on findings for identical inputs and settings.

## 0.4 — Help people resolve and share issues

- Group repeated findings by cause, list affected parts and show one representative example first. Explain which issues to fix first and who can fix them.
- Offer **Copy issue** and CSV export for supplier handoff. Keep XML snippets and rule IDs available under details. Exclude local paths and raw XML from the default handoff.
- Compare a corrected export with the last run. Show resolved, remaining and new findings. Flag changes in reference versions or check coverage that make the comparison unreliable.

**Ready when** a recipient can identify the affected part and application from the shared report, and the sender can verify the correction by rerunning Fitment.

## 0.5 — Make large catalogs comfortable to use

- Measure elapsed time, peak memory and time to first feedback on small, large and issue-heavy synthetic catalogs. Record hardware, build profile, data versions and check coverage.
- Add progress by stage and a cancel action. Keep the desktop responsive and allow another run immediately after cancellation.
- Use the measurements to prioritize changes. The parser currently retains every application. If memory is limiting, process individual checks in batches and keep compact indexes for catalog-wide checks. Compare findings, order and source locations against the baseline.

**Ready when** the largest agreed test catalog completes within published time and memory budgets on a representative user machine. A cancelled run cannot be mistaken for a completed report.

## 1.0 — Ship and verify the experience

Distribute test installers starting with the first desktop milestone. Test clean installs and upgrades on Windows and macOS. Preserve user settings and imported reference data. Include a sample, a short getting-started guide, documented limitations and a way to report issues without uploading catalogs.

Run the five-person test at each milestone with fresh participants. Include a catalog recipient, a supplier and a catalog specialist across the group. Observe where people hesitate, change the workflow and retest. Release when the usability target, accuracy fixtures, large-file budgets and installer checks pass.

## Engineering safeguards

- Keep rules and coverage decisions in shared Rust code. Keep the desktop focused on presenting results. Preserve CLI exit behavior, suppressions and machine-readable exports. Update [SARIF documentation](sarif.md), snapshots and rule help links for report changes.
- Use synthetic fixtures in the repository. Keep licensed reference data and customer files outside it.
- Run `cargo run -p xtask -- check` before pushing. It excludes desktop. Build the frontend and exercise the packaged desktop workflow separately using the [desktop guide](desktop.md).

## Later

Revisit PIES, hosted validation, custom rule configuration and advanced coverage analytics after the basic check, explain, share and recheck workflow is proven.
