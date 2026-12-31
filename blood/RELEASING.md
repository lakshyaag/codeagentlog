# Releasing the Blood preview

`blood-vX.Y.Z-alpha.N`, `-beta.N` and `-rc.N` are **prereleases**, currently only for Apple Silicon macOS. They do not change the stable Rust binary, installers or GitHub's Latest release. Never tag a Blood preview with a bare `vX.Y.Z`: that runs cargo-dist. Keep `tag-namespace = "v"` in `dist-workspace.toml` when regenerating the stable workflow with `dist generate --mode ci`.

## 1. Prepare a release PR

Use a clean checkout. Add notable changes under `## Unreleased` in `blood/CHANGELOG`, including PR numbers. Check previous previews with `git tag -l 'blood-v*' --sort=-version:refname`. Choose a fresh version. For the first release:

```sh
git switch main
git pull --ff-only origin main
git fetch origin --tags
version=0.4.0-alpha.1
tag=blood-v$version
git switch -c release/$tag
node blood/release.mjs prepare "$version"
node blood/release.mjs notes "$tag"
git diff -- blood/CHANGELOG blood/main.blood blood/package.blood
(cd blood && blood pkg fetch)
./blood/test.sh
CHECK_PERF=1 node blood/bench.mjs
```

`prepare` moves the pending notes into a dated section and updates the package, CLI and ATIF producer version. It doesn't commit, tag or publish anything. Review the release notes and the benchmark output, then:

```sh
git add blood/CHANGELOG blood/main.blood blood/package.blood
git commit -m "chore(blood): prepare $tag"
git push -u origin HEAD
gh pr create --base main --title "Release $tag" --body "$(node blood/release.mjs notes "$tag")"
gh pr checks --watch
```

Review the macOS archive from the **Blood preview** check. Merge the release PR only once the required checks pass. You can also include the preparation commit in an existing open feature PR before merging it.

## 2. Tag the reviewed merge commit

Use the release PR number, not the tip of a possibly newer `main`. The following block stops on an unmerged PR, a mismatch between version and tag, or an existing tag. Run from a clean working tree.

```sh
(
  set -eu
  pr=123  # replace with the merged release PR number
  tag=blood-v0.4.0-alpha.1
  git fetch origin main --tags
  sha=$(gh pr view "$pr" --json mergeCommit --jq '.mergeCommit.oid // empty')
  test -n "$sha" && git merge-base --is-ancestor "$sha" origin/main || exit 1
  git switch --detach "$sha"
  node blood/release.mjs notes "$tag"
  git tag -a "$tag" "$sha" -m "codeagentlog $tag"
  git push origin "refs/tags/$tag"
  git switch main
)
```

Only push that tag, not `--tags`. The tag workflow validates the version and changelog, runs the test suite, packages the binary as `codeagentlog-blood`, verifies its SHA-256 and smoke-tests the archive. A separate job publishes the archive and checksum with the matching changelog section. No manual `gh release create` is needed.

## 3. Verify and recover

```sh
gh run list --workflow blood.yml --event push --limit 5
gh run watch RUN_ID --exit-status  # replace RUN_ID with the tag run
gh release view blood-v0.4.0-alpha.1 --json isPrerelease,assets,body,url
```

Follow the [download instructions](README.md#try-the-preview) in a clean directory. Confirm the version and check `gh release view --json tagName` still shows the stable release. For a transient failure, inspect `gh run view RUN_ID --log-failed` and rerun with `gh run rerun RUN_ID --failed`. For a code or packaging fix, prepare a new preview number instead of moving a published tag.
