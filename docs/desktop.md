# Fitment desktop

Fitment runs on your computer. No account, internet connection or reference database is needed to check the built-in sample or a local catalog in Basic.

[First check](#your-first-check) · [Reference setup](refdb.md) · [Build from source](#build-the-app) · [Verify a build](#verify-a-build)

## Your first check

1. Open **Fitment**. Leave **Basic** selected and choose **Try a sample**.
2. Open **Missing vehicle** if it is not already selected. Part **BP-205** on application **17** has no vehicle. Its line number and original XML are available under **Technical details**.
3. Choose **Copy issue** for a plain-language explanation and suggested fix. For several issues use **Export → Save CSV**. Both omit file paths and raw XML. Review part numbers and application IDs before sending anything.
4. Choose **Check corrected sample**. The second file has a vehicle for application 17. Open **1 resolved** to review the earlier issue.

![After checking the corrected sample, the report shows one resolved issue, no remaining issues and no new issues](images/recheck.png)

**No issues found** applies to the checks listed under **What was checked?** In Basic, vehicle, part and qualifier IDs remain unverified. The sample uses invented data and ignores your exclusions.

## Check a real export

Choose **New catalog** and drop an ACES XML file or choose it from disk. A check starts immediately in Basic. Fitment never edits the original XML. Cancel a running check to discard its partial results. If the file cannot be read completely, fix the reported problem and try again.

- **Errors** identify missing or invalid records. Start here. Warnings need review and may describe legitimate differences between vehicles.
- **Search** by part, application, rule ID or message. Select a group and browse its affected records. Changing the on-screen filter keeps totals and exports intact.
- **Check again** reloads the same path. **Check corrected file** accepts another export. Both compare issues against the last successful report. A renamed file or shifted line numbers alone do not create a new issue.
- **Resolved** means the matching finding is absent from this run. If a supplier removed a record or changed application IDs, use **Compare** to investigate. A coverage warning means the files might not have been checked under comparable conditions.
- **Compare** shows added, removed and modified applications. See [matching rules](cli.md#compare-two-exports). This separate operation loads both parsed files into memory.

Choose **Enhanced** to verify supported IDs against your own licensed reference set. [Add all three datasets](refdb.md) and review the catalog and local release dates. An unknown or different date can explain a missing ID. If setup fails, repair the set or explicitly choose **Run Basic instead**.

## Preferences and privacy

Settings are local to the desktop profile. They control the initial issue filter, Enhanced worker count and an optional exclusions file. The editor validates [exclusion syntax](cli.md#exclude-reviewed-findings) before saving. An exclusion changes the report, so Fitment displays how many findings it hid.

The app retains the current and immediately preceding reports in memory during a recheck. Opening a new catalog drops the comparison. Each requested XML excerpt is limited to 4 KiB. If the original file changes, recheck it before inspecting an excerpt.

The app data folder for `com.fitment.desktop` contains `settings.json` and, after import, `references.duckdb`. Updating a release stages a complete replacement before activation. Disconnecting leaves files on disk. Existing Fitment databases can also be connected read-only.

Use [the issue form](https://github.com/PeytonNowlin/Fitment/issues/new/choose) with the app version, operating system, mode and a small synthetic example. Keep customer catalogs, private paths and licensed downloads out of issues. JSON, NDJSON and SARIF reports can contain local paths.

## Build the app

Install stable Rust, Node.js 22 or later, npm, a C++ toolchain and the [Tauri prerequisites for your operating system](https://v2.tauri.app/start/prerequisites/). Start in the repository root.

```sh
cd crates/fitment-desktop
npm ci
npm run tauri build
```

Look under `target/release/bundle` in the workspace root for the native bundle. On macOS, `npm run tauri build -- --bundles app` creates just the application. Development builds are for local testing. Check the [release checklist](../RELEASE.md) for distribution requirements.

For frontend development, `npm run tauri dev` starts Vite on port 1420 with the native app. Close the app and stop the development process when finished.

## Verify a build

From `crates/fitment-desktop`, run the checks below. The workspace Rust gate excludes desktop.

```sh
npm run check
npm run format:check
npm run test:ui
npm run test:native
cargo test --locked -p fitment-desktop
cargo clippy --locked -p fitment-desktop --all-targets -- -D warnings
```

- `test:ui` builds the production frontend and runs Playwright against the bundle without starting a server. It defaults to installed Chrome. For WebKit, run `npx playwright install webkit` then `FITMENT_BROWSER=webkit npm run test:ui` on macOS or Linux. Set `FITMENT_SCREENSHOTS` to an absolute output folder to save synthetic examples.
- Playwright supplies the native bridge for deterministic UI tests. The Rust suite verifies the sample payload in `tests/review.json`. Regenerate only after intentional changes with `FITMENT_UPDATE_FIXTURES=1 cargo test -p fitment-desktop desktop_review_payload`.
- `test:native` builds the frontend, launches a separate Tauri test executable in a fresh profile and drives a real webview. It exercises sample rechecks, local XML excerpts, CSV output, malformed input, synthetic reference setup, all eight checks and catalog comparison. It requires a graphical session. It does not use your regular settings or clipboard.
- A plain Cargo build may create a placeholder frontend if `dist` is missing. Always build the real UI before packaging. Test the resulting installer on each target operating system.
