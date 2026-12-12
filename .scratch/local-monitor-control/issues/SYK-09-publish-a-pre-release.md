# SYK-09: Publish a pre-release from a tag

Status: ready-for-agent
Blocked by: SYK-08

## What to build

A way to install SammyDeck without building it. Pushing a version tag makes GitHub build the macOS app and attach it to a GitHub release marked as a pre-release. The first one, `v0.1.0-alpha.1`, closes milestone 2.

The release is unsigned. The README says how to open an unsigned app on macOS and what that costs: the Keychain asks again after every update.

## Acceptance criteria

- [ ] Pushing a tag `v*` builds the universal macOS app in GitHub Actions and attaches it to a GitHub release for that tag.
- [ ] A tag with a pre-release part (`-alpha.1`) makes a release marked as a pre-release.
- [ ] The app's version is the tag's version.
- [ ] The README says where to download it, how to open an unsigned app, and what is known not to work yet.
- [ ] `v0.1.0-alpha.1` is published, installed from the release on a Mac, and controls a real Monitor. The tag is pushed only when the user says so.

## Notes

Not in this issue: updating from inside the app, the Windows installer, signing and notarization. They belong to milestone 4.

## Comments
