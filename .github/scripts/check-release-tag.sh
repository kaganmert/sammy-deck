#!/usr/bin/env bash
# Checks that a release tag names the version of the app in this checkout, and
# says whether that version is a pre-release.
#
#   check-release-tag.sh v0.1.0-alpha.1
#
# Prints `version=` and `prerelease=` lines, as a GitHub Actions step takes its
# outputs. Fails, printing why, when the tag is not `v` followed by the version
# in Cargo.toml: what a release is called and what the app says it is must not
# differ.
set -euo pipefail

tag=${1:?usage: check-release-tag.sh <tag>}

version=$(cargo metadata --no-deps --format-version 1 |
  jq -r '.packages[] | select(.name == "sammy-deck") | .version')

if [ -z "$version" ]; then
  echo "::error::This checkout has no package named sammy-deck to take the app's version from." >&2
  exit 1
fi

if [ "$tag" != "v$version" ]; then
  echo "::error::The tag is $tag and the app's version in Cargo.toml is $version. Set the version, merge that, and tag the commit it ends up in." >&2
  exit 1
fi

# A pre-release has a part after a hyphen (0.1.0-alpha.1). Build metadata, after
# a plus, may hold a hyphen of its own and says nothing about it.
case "${version%%+*}" in
  *-*) prerelease=true ;;
  *) prerelease=false ;;
esac

echo "version=$version"
echo "prerelease=$prerelease"
