# Timeline updates and Antigravity reply previews

Draft for JiangWeixian/ohmyc · 2027-01-01 · Revision 3

## First release

Ship managed Timeline updates for **Codex, OpenCode and Antigravity Desktop together**. Users choose which existing installations OhMyC may manage once. Each subsequent OhMyC release supplies its own tested plugin build. A separate plugin release alone changes nothing.

Defer Claude Code. The updater must skip its discovery, prompts, registration, files and hooks. Existing integrations continue unchanged. T3 Code reads its own database and needs no Timeline update.

## Two distinct failure modes

A readable history database does not prove a working hook. A missing completion event can leave the panel silent. A completion without preview text already displays **Replied**. Managing installations addresses stale hooks. The final-message change addresses missing text.

## One choice per installation

- On first launch, after an app upgrade and on an explicit check, inspect host registrations and enabled user-level installations. Show eligible copies together with separate selections, location, current and target builds, any source changes and future update behavior. **Manage selected** grants consent only to the selected copies. **Keep manual** remembers a decline. Dismissing writes nothing.
- Keep **Timeline plugin** available in ⌘K → Updates and during onboarding, even offline, with unreadable history or without a pending desktop update. **Stop managing** cancels queued work and prevents further automatic writes. Keep a usable installed version in place. If an interrupted Codex transaction leaves no usable Timeline installation at any step, explain what is missing and offer **Restore previous installation**. This includes both a missing marketplace and a registered replacement without a working plugin. Restore only the journaled installation, subject to integrity and idle checks. Preserve unexpected edits and leave management off.
- Bind consent to the host, scope, source, installation identity and verified contents. Only a committed update or rollback may transfer it. Require new consent after external replacement, including a same-path reinstall. Preserve pins unless the user explicitly selects that exact OpenCode pin. Preserve local edits, disabled plugins, symlinks and project overrides. Skip unknown, missing or conflicting installations and explain why. Never install a second copy.
- Keep a verified target or a newer compatible build. A newer incompatible build stays read-only with the incompatibility reason until a compatible desktop release or a manual change. Do not retry writes or automatically downgrade it. Wait for the relevant host to close. A pause or failure in one host leaves the others free to update.

## Host-specific changes

| Host | Update and recovery |
| --- | --- |
| Codex | Resolve the enabled `timeline@ohmyc` through the CLI. Use a verified, versioned local marketplace managed by OhMyC. Disclose the source switch during adoption. Migrate only an official Timeline-only source whose original registration and exact build can be restored. Preserve the source, revision and plugin state before switching. Reinstall through the CLI and verify the selected runtime. Restore the prior source and build through the CLI on failure. Never patch the cache or grant hook trust. |
| OpenCode | Locate the effective user-level npm entry under `plugin` or `plugins`. Offer adoption for a verified official package, including an exact npm pin matching its own cache and lockfile. Show the pin, target and source change before consent. Keep ranges, custom tags and conflicting resolutions manual. Switch only the selected entry to the verified local package and preserve comments, other plugins and project configuration. A later manual pin needs fresh consent. OpenCode v2 supplies live assistant events. |
| Antigravity Desktop on macOS | Match the registered directory against a trusted file manifest. Stage and verify outside discovery on the same volume. Use atomic directory exchange and retain the old directory outside discovery for recovery. Track the volume, file ID and creation time across swaps. |

**OpenCode release gate.** Prove in a clean home that the supported loader uses the verified local package and its dependencies without a fresh registry resolution, including offline and with a cold cache. Before adoption, retain the previous package bytes, original entry and host resolution record. Require a host-supported way to restore that exact resolution after the registry advances. On failure restore the resolution and only the unchanged owned entry, then verify the previous build. If either guarantee is unavailable, explain the limitation before editing anything. A detection-only implementation does not meet the three-host release criteria.

**OpenCode rollback.** Restore the original npm pin verbatim if its cache, lockfile, directory and package still match. If the cache has changed or disappeared, select the retained copy of the same build offline. For the 2.0.0 and 2.1.0 packages the local loader needs the `dist` directory, which contains their only `index.js`. Leave the npm cache untouched. A floating npm entry always rolls back to the retained build.

**Installation identity.** For Codex bind the CLI registration, marketplace root and active plugin directory. For OpenCode bind the effective configuration file, entry, scope and resolved package directory. Include canonical paths, filesystem IDs, creation times and content hashes. Bind v1 activity to the expected build and the emitting runtime directory identity, derived by both sides from that directory. Confirm only a unique match to the active registration. Shared resolutions, ambiguous sources and uncertain identity block adoption or pause writes and prevent activity confirmation. A byte-identical external reinstall still requires consent.

**Migration evidence.** In a temporary home, Codex CLI 0.179.0 switched local marketplace copies from 2.2.2 to 2.2.3 and back. The installed hook manifest and runtime matched each source. It rejected a second source with the same name. Production adoption must verify the source transition and full hook restoration before removing any registration. A local Antigravity copy labelled 2.0.0 matched all 103 paths, Git modes and file contents at [6c14f2d](https://github.com/JiangWeixian/ohmyc-plugins/tree/6c14f2ddc8ebea910311d4fc260f1ba810df121a/plugins/timeline). Reproduce the complete manifest at release time and reject extra, missing or changed files.

## Release and recovery

Release the preview-capable plugin first. Desktop CI bundles verified assets and a separately signed manifest binding app version, channel, supported hosts, tested builds, compatibility ranges, capabilities, artifact digests and known legacy manifests. Verify the signature with a pinned production key and check the binding and contents before managed writes. Keep drafts and unverifiable bundles read-only. Test stable and canary independently.

Use a lock and durable recovery record per installation. Verify prerequisites, a restorable previous build and the target before changing anything. Recheck consent, host inactivity and original state before switching. Journal intermediate states, verify registration and installed files, then commit the new identity. On failure or interrupted startup, restore only a recognized transaction state with valid consent and an idle host. Preserve unexpected edits, pause and offer Retry. Leave Timeline history untouched.

Distinguish **Configured**, **Installed** and **Active**. A config edit alone does not prove installation. Confirm activity only on a fresh, matching, post-update session event. Add optional build and installation identifiers to v1 events. Treat them as observations, never authorization. Missing or stale evidence remains unconfirmed. Disabling the panel clears confirmation and keeps the socket off.

## Final replies

Keep **Working** unchanged. On a matched, fully idle, successful Antigravity `Stop`, take only the final completed model response for the current prompt and conversation. Send visible `content` as `turnFinished.replyPreview` over the existing local socket, normalized to at most 180 Unicode code points. Exclude thinking, tools, prompts and earlier messages. Do not persist previews or replay them from history.

Keep main and side conversations separate. Missing or uncertain final text falls back to status. Failed and interrupted turns carry no preview. Preserve current read and approval rules. The task queue and bell show the same unread result.

## Release checks

- In isolated homes, rehearse adoption, a second automatic upgrade, rollback and revocation for **each of the three hosts**. Test mixed selection and one failed update. Verify that Claude Code stays untouched and the other selected hosts succeed.
- Cover Codex source conflicts and trust prompts. Revoke management after removing the old marketplace and, in a separate run, after adding its replacement but before reinstalling Timeline. In both cases verify restore-only returns the original usable plugin and leaves management off.
- Test OpenCode pins, shared resolutions, concurrent edits and rollback after a registry change. Relaunch Antigravity during recovery. Verify one discoverable copy per host after success or recovery. Reject a tampered artifact even with a replaced digest. Test offline revocation, byte-identical reinstall and a newer incompatible build on every host.
- Replay a tool step followed by a Chinese final answer through the packaged Antigravity hook. Check both panel views, concurrent side replies, missing text and duplicate Stops. Verify that Codex and OpenCode v2 retain their existing final previews.

<!-- gstack:office-hours:concerns:start -->
## Reviewer Concerns

Disposition: COMPLETED

Stop: PASS

No unresolved findings.
<!-- gstack:office-hours:concerns:end -->
