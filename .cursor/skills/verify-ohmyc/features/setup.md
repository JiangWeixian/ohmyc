# Connection gate

Users opening OhMyC can see why the local monitor is unavailable and where to find installation instructions. Connected users go directly to Timeline.

## Sub-features

- `setup-missing` explains the missing store.
- `setup-unreadable` identifies an inaccessible store.
- `setup-error` explains a failed connection check.
- `setup-connected` sends connected users to Timeline.

## How to get to it (user POV)

- Launch OhMyC with a missing, unreadable or unavailable monitor.
- Launch with a working connection or revisit `/onboard` after connecting.

## Driving it with Playwright

Preconditions:

- Run `.cursor/skills/verify-ohmyc/ui.mjs setup`. Require the ready Timeline baseline and all three disconnected fixtures.

- **Open without a store.** Load `/?scenario=missing`. Expect `/onboard`, the heading `Monitor not connected`, installation guidance and no additional connection error.
- **Open with an inaccessible store.** Load `/?scenario=unreadable`. Expect `Local monitor store exists but could not be opened.`
- **Open after a connection error.** Load `/?scenario=error`. Expect the message that OhMyC could not confirm the monitor connection.
- **Check available actions.** In each disconnected state require `Check again` and `Open install instructions` pointing to `https://github.com/JiangWeixian/ohmyc-plugins`. The `Primary` rail must be absent.
- **Return connected.** Load `/onboard?scenario=ready`. Expect `/explore/timeline` and the navigation rail.
- **Proof.** Inspect `setup.zip` and the four `setup-*.txt` and PNG pairs.

## Gotchas

- This verifies the destination of the link and the presence of retry. It does not follow the external link, install the plugin or exercise retry against a live store.
- Fail if any disconnected fixture shows Timeline or if the connected fixture remains on onboarding.
