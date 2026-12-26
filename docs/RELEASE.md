# Release Guide

This guide is for OhMyC maintainers publishing npm packages or desktop
installers. The npm and desktop release pipelines are independent. Publishing
one does not publish the other.

## Release Branches

| Branch | Purpose | Publication |
| --- | --- | --- |
| `develop` | Hotfixes, stable npm releases, and desktop canary builds | Stable npm packages through Changesets and desktop canary updates |
| `main` | Stable desktop releases | Desktop installers and updates from verified version tags |
| `next` | Development and testing for the next version | Manually triggered npm snapshots; select this branch for desktop draft builds |

Target hotfix pull requests at `develop` and next-version work at `next`.
After a hotfix or stable version update lands, merge `develop` back into `next`
so the next version keeps those fixes and version changes. When the next version
is ready for a stable release, merge the intended changes from `next` into
`develop`. CI checks pull requests targeting either branch.

## Release Types

| Release | Use it for | Trigger | Result |
| --- | --- | --- | --- |
| Desktop draft | Testing desktop installers from a branch | Manually run **Build Desktop App** with `draft` (no tag) | Creates or updates that branch's fixed-slot draft GitHub Release without changing an update feed |
| Desktop canary | Publishing prerelease installers and updates from `develop` | Push to `develop` | Creates an immutable canary GitHub Release and updates `updater-canary` after both platform builds pass |
| Desktop stable | Publishing stable macOS and Windows installers and updates | Push a `vX.Y.Z` tag contained in `main`, or manually run **Build Desktop App** with `official` and that tag | Creates an immutable stable GitHub Release and updates `updater-stable` after both platform builds pass |
| Snapshot release | Testing unpublished package changes from `next` | Manually run **Snapshot Release** | Publishes affected public packages to npm with the `snapshot` dist-tag |
| Package release | Publishing stable npm packages | Push to `develop` | Opens or updates a Changesets version PR, then publishes after that PR is merged |

## Release Flow

1. For the next version, merge implementation changes and Changesets into `next`.
   Run **Snapshot Release** manually to publish npm snapshots. Run **Build Desktop
   App** from `next` with `draft` when desktop installers need testing.
2. For a hotfix or stable version, merge the release changes into `develop`.
   **Release** opens or updates a Changesets version PR. Review and merge that PR
   into `develop` to publish stable npm packages.
3. For stable desktop installers and updates, push a version tag on a verified
   `main` commit. The tag starts **Build Desktop App**.

Pushing to `next` runs CI but does not publish a snapshot. npm publishing and
desktop builds remain independent; publishing one does not publish the other.

## Build a Desktop Draft

Use a draft to test installers built from a branch before creating an official
version tag. Drafts use a **per-branch fixed slot**: the same branch always
updates one draft GitHub Release (no version inventing, no draft pile-up on
that branch).

1. Push the branch to build. Use `next` for next-version testing; hotfix branches
   can also produce draft installers for validation.
2. Open **Actions → Build Desktop App → Run workflow**.
3. Select the branch from the **Use workflow from** control.
4. Leave `tag` empty (ignored for draft).
5. Select `draft` for `release_kind`.
6. Run the workflow.
7. Download and test the generated artifacts from that branch's draft GitHub
   Release.

### Draft identity

| Field | Value |
| --- | --- |
| GitHub Release tag | `v0.0.0-draft-{branch-slug}` |
| Release title | `OhMyC draft ({branch})` |
| macOS bundle version | `0.0.0-draft-{branch-slug}` |
| Windows MSI bundle version | `0.0.0-1` (MSI-safe small prerelease id) |

Branch slug rules: lowercase, non `[a-z0-9]` → `-`, collapse repeats, trim,
max 40 characters. Example: `hotfix/geek-design` → tag
`v0.0.0-draft-hotfix-geek-design`.

Draft builds check out the branch selected in **Use workflow from**. Re-running
draft on the same branch overwrites that slot's assets. Different branches get
different slots and do not overwrite each other.

Draft builds use the `development` GitHub environment. They do not receive
production updater signing secrets or create updater packages and signatures.
Their GitHub Releases contain only the macOS DMG and Windows NSIS and MSI
installers. The publish job runs publisher code from `develop`, not from the
selected draft branch.

## Publish a Stable Desktop Release

Stable desktop releases require an exact `vX.Y.Z` tag whose commit is contained
in `main`. The workflow rejects prerelease tags and tags outside `main`.

1. Confirm that the release commit is merged into `main` and all
   release-candidate checks pass.
2. Choose a version greater than the current stable feed, for example `v0.2.0`.
3. Create an annotated tag on the exact release commit and push it:

   ```bash
   git fetch origin main
   git tag -a v0.2.0 origin/main -m "OhMyC v0.2.0"
   git push origin v0.2.0
   ```

4. Wait for **Build Desktop App** to finish. The tag push starts the workflow.
5. Verify that both platform builds passed before publication started.
6. Download and test the macOS DMG and Windows EXE and MSI installers.
7. Review the release title, notes, version, attached assets, and stable update
   feed before announcing the release.

To run the same stable release manually, open **Actions → Build Desktop App →
Run workflow**. Enter the existing tag in `tag` and select `official` for
`release_kind`. The same version and `main` containment rules apply.

Do not move or recreate a stable release tag after publication. Publish a new
patch version for corrections. Rerunning a workflow keeps matching immutable
assets and fails if an existing asset has different contents.

## Publish a Canary Desktop Release

Every push to `develop` starts a canary build. The workflow selects the next
patch after the greatest formal stable tag and appends the workflow run number.
For example, `v0.2.0` makes the next canary core `0.2.1`, and run 42 publishes
`0.2.1-canary.42`. If no formal stable tag exists, the workflow uses the base
version in `tauri.conf.json` without incrementing its patch.

The macOS app and Windows NSIS installer use the canary SemVer. Windows MSI
uses a numeric four-part WiX version that appends the run number to the canary
core. For example, `0.2.1-canary.42` produces MSI version `0.2.1.42`. The release
asset filename retains `0.2.1-canary.42`.

A rerun recomputes the canary identity from the formal tags present at that
time. Adding a formal stable tag before a rerun can advance the canary core.
The workflow publishes the versioned release and replaces the canary feed only
after the macOS ARM64 and Windows x64 builds both pass. An older finishing run
cannot replace a newer feed.

## Desktop Update Channels

The desktop app checks `updater-stable` or `updater-canary`, never both in one
check. It downloads and verifies an available update in the background. Only
**Restart and Install Update** installs it and restarts the app. Switching
channels checks immediately but does not allow a downgrade.

The update manifest uses the macOS `.app.tar.gz` package and the Windows NSIS
`-setup.exe` package. DMG and MSI files remain available for manual installation
and do not participate in automatic updates. Existing users must manually
install the first updater-enabled package.

Draft releases keep their existing per-branch fixed slots and never update
either channel feed.

## Configure Updater Signing

One password-protected Tauri updater keypair signs both channels. Generate it
once with this command:

```bash
pnpm --filter @ohmyc/desktop tauri signer generate -- -w ~/.tauri/ohmyc.key
```

Store the private key contents in the `TAURI_SIGNING_PRIVATE_KEY` secret on the
`production` GitHub environment. Store its password in
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` on the same environment. Back up both
offline. Never commit or print the private key. Only the public key belongs in
`packages/desktop/src-tauri/tauri.conf.json`.

Only the **Build platform artifacts** step receives these secrets, and only for
non-draft builds. The workflow uses `production` for canary and stable builds
and `development` for drafts. Restrict the `production` environment to the
branches and tags allowed to publish desktop updates.

Tauri embeds the candidate version in each updater signature. Publication
rejects legacy signatures without a version and signatures for another version.
The desktop updater also requires this signed version before installation.

These updater signatures do not replace Apple Developer ID, notarization, or
Windows code-signing certificates. Losing the private key prevents new updates
for clients that trust the current public key.

## Bootstrap the Update Feeds

Create two non-draft prereleases before the first canary or stable publication.
Use the fixed tags `updater-stable` and `updater-canary`, and note in each release
that automation manages its assets. The runtime endpoints are these exact URLs:

```text
https://github.com/JiangWeixian/ohmyc/releases/download/updater-stable/latest.json
https://github.com/JiangWeixian/ohmyc/releases/download/updater-canary/latest.json
```

The first publication can bootstrap an empty fixed release. It uploads
`latest.json` after all versioned assets are available. Later publications stage
and verify `latest.next.json` before replacing the feed. If `latest.json` is
missing, publication recovers a staged `latest.next.json`. Any other missing
established feed stops publication.

Before replacement, the publisher preserves the current feed as
`latest.backup.json`. If renaming the staged feed fails, the publisher restores
the backup and reports the error. Do not create per-platform feed releases or
use GitHub's `releases/latest/download` alias.

## Prepare a Package Change

This repository publishes `@ohmyc/cli` and `@ohmyc/timeline` to npm.
The CLI bundles timeline code, erases type imports from the private
`@ohmyc/shared` workspace and copies the plugin into `dist/plugins/timeline`.
Installing the CLI does not require a separate timeline package.

Select `@ohmyc/timeline` for library releases. Also select `@ohmyc/cli` when
a change affects its bundled code. Publishing the library alone does not
update existing CLI or plugin bundles.

```bash
pnpm changeset
```

Choose the semantic version impact and commit the generated file under
`.changeset/` with the implementation.

After `pnpm build`, run `.agents/skills/verify-ohmyc/dashboard.py package`
with npm and jq available. This installs the packed CLI in a temporary
consumer project and checks version reporting, bundled plugin registration
and sync without workspace dependencies.

Do not add a package release for changes limited to private packages such as
`@ohmyc/ui` or `@ohmyc/desktop`. A Changeset may record a private-only change
with an empty frontmatter block when the repository needs a release note without
publishing a package.

## Publish a Snapshot Package Release

Use a snapshot to test affected public packages without assigning their next
stable versions.

1. Merge the implementation and its Changeset into `next`.
2. Open **Actions → Snapshot Release → Run workflow**.
3. Select `next` in **Use workflow from**. No branch input is needed: the
   workflow always checks out `next`.
4. Run the workflow and wait for the `version` job to finish.
5. Read the workflow log to record the generated snapshot versions.
6. Install the required package with the `snapshot` dist-tag or the exact
   generated version, then verify it in a clean consumer project.

The workflow runs these commands in an ephemeral checkout:

```bash
pnpm ci:snapshot
pnpm ci:prerelease
```

`ci:snapshot` generates versions with the `snapshot` suffix. `ci:prerelease`
builds the workspace and publishes affected public packages with the npm
`snapshot` dist-tag, without creating Git tags.

The source is fixed to `next`, even if the workflow is dispatched from another
ref. Snapshot version changes stay in the runner checkout and are not committed
back to `next`.

The equivalent CLI command is:

```bash
gh workflow run snapshot-release.yml --ref next
```

## Publish a Stable Package Release

The **Release** workflow uses Changesets to separate versioning from
publication.

1. Merge all intended release changes and their Changeset files into `develop`.
2. Wait for **Release** to open or update the `chore: update versions` pull
   request.
3. Review the package versions, changelogs, internal dependency updates, and
   lockfile changes in that pull request.
4. Run the release-candidate checks against the version pull request.
5. Merge the version pull request into `develop`.
6. Wait for **Release** to build the workspace and publish the versioned public
   packages to npm.
7. Verify each published package and version on npm and install it in a clean
   consumer project.

The workflow watches only pushes to `develop`. `next`, `main`, `master`, and
`releases/*` do not trigger stable package publication. Changesets uses
`develop` as its comparison base.

The workflow publishes only non-private packages selected by pending
Changesets. The root project and packages with `"private": true` are not
published.
