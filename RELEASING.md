# Releasing codeagentlog

Tagging `vX.Y.Z` (or a prerelease `vX.Y.Z-alpha.N`, `-beta.N`, `-rc.N`) triggers `.github/workflows/ci.yml` to build, test, and publish archives and installers for Apple Silicon macOS, Linux x86_64, and Windows x86_64.

## 1. Prepare a release commit

Use a clean `main` checkout. Add notable changes under `## Unreleased` in `CHANGELOG`, including PR numbers. Check previous versions with `git tag -l 'v*' --sort=-version:refname`.

```sh
git switch main
git pull --ff-only origin main
git fetch origin --tags
version=0.4.1
tag=v$version
node release.mjs prepare "$version"
node release.mjs notes "$tag"
git diff -- CHANGELOG main.blood package.blood
blood pkg fetch
./test.sh
CHECK_PERF=1 node bench.mjs
```

`prepare` moves `## Unreleased` into a dated section and updates `package.blood` and `main.blood`. Review the diff, then commit and push to `main` (or open a release PR and wait for CI):

```sh
git add CHANGELOG main.blood package.blood
git commit -m "chore: prepare $tag"
git push origin main
```

## 2. Tag the reviewed commit

```sh
(
  set -eu
  tag=v0.4.1
  git fetch origin main --tags
  node release.mjs notes "$tag"
  git tag -a "$tag" origin/main -m "codeagentlog $tag"
  git push origin "refs/tags/$tag"
)
```

Only push that tag, not `--tags`. The tag workflow validates `CHANGELOG` and `package.blood`, builds and runs the full test suite on macOS arm64, Linux x86_64, and Windows x86_64, packages archives + `.sha256` checksums, and creates the GitHub Release with `codeagentlog-installer.sh` and `codeagentlog-installer.ps1`.

## 3. Verify

```sh
gh run list --workflow ci.yml --event push --limit 5
gh release view v0.4.1 --json isPrerelease,assets,body,url
```
