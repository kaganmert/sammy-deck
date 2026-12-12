# SYK-09: Publish a pre-release from a tag

Status: ready-for-agent
Blocked by: SYK-08

## What to build

A way to install SammyDeck without building it. Pushing a version tag makes GitHub build the macOS app and attach it to a GitHub release marked as a pre-release. The first one, `v0.1.0-alpha.1`, closes milestone 2.

The release is unsigned. The README says how to open an unsigned app on macOS and what that costs: the Keychain asks again after every update.

## Acceptance criteria

- [x] Pushing a tag `v*` builds the universal macOS app in GitHub Actions and attaches it to a GitHub release for that tag.
- [x] A tag with a pre-release part (`-alpha.1`) makes a release marked as a pre-release.
- [x] The app's version is the tag's version.
- [x] The README says where to download it, how to open an unsigned app, and what is known not to work yet.
- [ ] `v0.1.0-alpha.1` is published, installed from the release on a Mac, and controls a real Monitor. The tag is pushed only when the user says so.

## Notes

Not in this issue: updating from inside the app, the Windows installer, signing and notarization. They belong to milestone 4.

## Comments

**Written on `feature/SYK-09`. The workflow has not run: it runs when a tag is pushed, and the tag is pushed only when the user says so.** So the first three criteria and the last stay open until `v0.1.0-alpha.1` exists. The one ticked is the README, which is in this change.

What is here:

- `.github/workflows/release.yml`: on a pushed tag `v*`, builds the universal macOS app with the same steps as the macOS build in CI, and has `tauri-action` make a GitHub release for the tag and attach the `.dmg`.
- `.github/scripts/check-release-tag.sh`: refuses a tag that is not `v` and the version in `Cargo.toml`, and says whether the version is a pre-release, which the workflow hands on as the release's mark.
- The version is `0.1.0-alpha.1`, in one place: `[workspace.package]` in `Cargo.toml`. `tauri.conf.json` and `package.json` no longer hold one of their own.
- The README has Install (where to download, how to open an unsigned app, what that costs, what does not work yet) and Releasing.

What was measured, on this Mac:

- The script, run by hand: the tag of the version answers `version=0.1.0-alpha.1` and `prerelease=true`; a tag of another version fails and says both; in a scratch workspace a version `1.2.3` answers `prerelease=false`, and so does `1.2.3+build-7`, whose hyphen is in the build metadata. It was written in one go, not test first.
- `actionlint` accepts both workflows.
- `pnpm tauri build` (Apple silicon only; the universal build is CI's): `SammyDeck.app` and `SammyDeck_0.1.0-alpha.1_aarch64.dmg`. Its `Info.plist` says version `0.1.0-alpha.1`, minimum system 13.0, `LSUIElement`, and the reason for reaching the local network. `codesign` reports an ad hoc signature with sealed resources and finds the app valid on disk; `spctl` rejects it, as it does every app that is not notarized.
- That build, started with a configuration directory of its own and no paired Monitor: it kept running and the Deck's window was on screen.

Decisions worth knowing about:

- **The tag must be the version that is in the repository**; the workflow does not write the tag's version into the build. What is tagged is then what was built, and `sammy` and the probe report built from that tag say the same version as the app. It makes releasing two steps: set the version and merge, then tag.
- **Signed ad hoc** (`signingIdentity: "-"`). It is not a Developer ID signature and changes nothing about Gatekeeper refusing the first launch. It gives the app a whole, sealed signature, without which macOS on Apple silicon calls a downloaded app damaged and offers no way to open it.
- **The app is called SammyDeck** (`productName`), so the file is `SammyDeck.app`. The program inside is still `sammy-deck`. Nothing stored goes by either name.
- **macOS 13 is the oldest the app says it runs on**, as the spec does.
- **`NSLocalNetworkUsageDescription`**: macOS asks before an app reaches the local network, and shows this as the reason.
- **On Windows only the setup program is built** (`src-tauri/tauri.windows.conf.json`). An `.msi` cannot carry `0.1.0-alpha.1`: the part after the hyphen has to be a number. Which Windows installer there is to be is milestone 4's question.
- **The release is a draft until the app is attached to it**, and is published by the workflow's last step, so a build or an upload that fails leaves nothing public. It is made without the files the in-app update would need, which is not there yet.
- **The tag has to be on a commit of `main`**, which the workflow checks. It does not run the tests again: CI ran them there.

Found in review and fixed: `pnpm tauri build` on a Windows machine would have failed at the `.msi`, since only CI was told to leave it out (it is in the configuration now); a release was public before anything was attached to it; a tag on any commit would have published; the README called the builds unsigned next to saying they are signed ad hoc, said the app was tried on a model it had only been run against by its developer, said every macOS asks before the local network is reached, and said the Keychain asks where it does not, on the build that stored the token; the script's name said it tags; a cache of the build that a tag can never be served from.

Known and left: `tauri-action` attaches the app as a `.tar.gz` next to the `.dmg`; the README names the `.dmg`. The README's Install speaks of a release from the moment this is merged, which is before the tag is pushed.

Not known, and only a release will tell: whether the workflow passes at its first run (the build step is CI's; making the release as a draft, attaching to it and publishing it are new); what macOS says, in which words, when the downloaded app is first opened, and whether Open Anyway is where the README says on the user's macOS; whether the permission to reach the local network is asked for and kept by an app signed ad hoc, also across an update; the Intel half of the universal app; whether the Windows setup program builds with this version (the pull request's CI will say).

Not verified: everything the last criterion asks for. Downloading the release, opening it on a Mac and controlling a real Monitor with it is the user's to do.

**`v0.1.0-alpha.1` is published.** The user said to push the tag on 2026-12-12; it is on the commit of `main` this issue was merged in. The workflow passed at its first run, every step: the tag is on `main`, the tag is the app's version, the build, the draft release, and publishing it. The release is at <https://github.com/kaganmert/sammy-deck/releases/tag/v0.1.0-alpha.1>: not a draft, marked as a pre-release, named SammyDeck 0.1.0-alpha.1, with `SammyDeck_0.1.0-alpha.1_universal.dmg` and the same app as a `.tar.gz` attached.

That ticks the first three criteria. The third rests on the step that refuses a tag that is not the version in `Cargo.toml`, on the name the bundler gave the file, and on the local build, whose `Info.plist` said that version; the app in the release was not opened to read its own.

Still open, and the user's to do: download the `.dmg` from the release, open it on a Mac and control a real Monitor with it. That is also what will say what macOS shows when the app is first opened, whether it asks for the local network, and how the Keychain behaves with the tokens `sammy` and the development builds stored.
