# Connection gate

Users opening OhMyC can see why the local monitor is unavailable and where to find installation instructions. Connected users go directly to Timeline.

## Sub-features

- `setup-missing` explains the missing store.
- `setup-unreadable` identifies an inaccessible store.
- `setup-error` explains a failed connection check.
- `setup-retry` rechecks the store without reloading.
- `setup-connected` sends connected users to Timeline.

## How to get to it (user POV)

- Launch OhMyC with a missing, unreadable or unavailable monitor.
- After connecting the store, click Check again. Alternatively, launch with a working connection or revisit `/onboard` after connecting.

## Driving it with Playwright

Preconditions:

- Run `.cursor/skills/verify-ohmyc/ui.mjs setup`. Require the ready Timeline baseline and all three disconnected fixtures.

- **Open without a store.** Load `/?scenario=missing`. Expect `/onboard`, the heading `Monitor not connected`, `Install the OhMyC plugin` and no additional connection error.
- **Open with an inaccessible store.** Load `/?scenario=unreadable`. Expect `Local monitor store exists but could not be opened.`
- **Open after a connection error.** Load `/?scenario=error`. Expect the message that OhMyC could not confirm the monitor connection.
- **Check available actions.** In each disconnected state require `Check again` and `Open install instructions` pointing to `https://github.com/JiangWeixian/ohmyc-plugins`. The `Primary` rail must be absent.
- **Retry.** Switch the missing fixture to ready without reloading, click `Check again` and require the Timeline URL and navigation rail.
- **Return connected.** Load `/onboard?scenario=ready`. Expect `/explore/timeline` and the navigation rail.
- **Proof.** Inspect `setup.zip` and the five `setup-*.txt` and PNG pairs.

## Gotchas

- This verifies the destination of the link and a successful retry with mock transport. It does not follow the external link, install the plugin or exercise retry against a live store.
- Fail if any disconnected fixture shows Timeline or if the connected fixture remains on onboarding.
