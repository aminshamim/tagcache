# Releasing

How a new version of TagCache gets built and published. Everything is done by GitHub Actions;
the workflows are in [`.github/workflows/`](https://github.com/aminshamim/tagcache/tree/main/.github/workflows).

## Releasing the server

1. Change `version` in `Cargo.toml` and the number in `VERSION`, then run `cargo check` so `Cargo.lock` follows.
2. Merge to `main`.

That is all. On every push to `main` the **Release** workflow reads the version from `Cargo.toml`.
If there is no GitHub release for that version yet, it:

1. runs the tests and builds the dashboard;
2. builds `tagcache` and `bench_tcp` for Linux (x86_64 and ARM64, glibc and musl), macOS (Intel and Apple Silicon) and Windows;
3. builds `.deb` and `.rpm` packages for x86_64 and ARM64;
4. creates the GitHub release `vX.Y.Z` with every file and a `SHA256SUMS` list;
5. pushes a multi-platform Docker image to `ghcr.io/aminshamim/tagcache` (`X.Y.Z` and `latest`);
6. updates the Homebrew formula in `aminshamim/homebrew-tap`.

When the release has finished, the **Documentation site** workflow runs again and republishes the
APT repository (`https://aminshamim.github.io/tagcache/apt`) with the new `.deb` files.

If a release for that version already exists, the workflow does nothing. Pushing a tag `vX.Y.Z`
that matches `Cargo.toml`, or running the workflow by hand, always builds and publishes.

Each package is also uploaded under a name without the version (`tagcache-linux-amd64.deb`,
`tagcache-linux-x86_64.rpm`, ...), so links of the form
`https://github.com/aminshamim/tagcache/releases/latest/download/<file>` always give the newest release.

## One-time setup

| What | Where | Needed for |
|---|---|---|
| Secret `HOMEBREW_TAP_DEPLOY_KEY` | The private half of an SSH key whose public half is a deploy key **with write access** on `aminshamim/homebrew-tap` (that repository → Settings → Deploy keys). Store it in this repository under Settings → Secrets and variables → Actions | Updating Homebrew. Without it that step is skipped with a warning and the rest of the release still happens |
| Make the Docker image public | After the first release: your GitHub profile → Packages → `tagcache` → Package settings → Change visibility → Public | `docker pull` without signing in |
| Pages source "GitHub Actions" | Repository Settings → Pages → Build and deployment → Source | Publishing this documentation site |
| Secret `APT_SIGNING_KEY` | The private GPG key (ASCII-armoured, no passphrase) that signs the APT repository. Its public half is `packaging/apt/tagcache.asc`; the two must match or the workflow stops | `sudo apt install tagcache` from the repository. Without it the repository is not published and the docs site still is |

## The documentation site

The **Documentation site** workflow builds `docs/` and publishes it to GitHub Pages whenever a
change to `docs/` or to a client library's README reaches `main`.

## The APT repository

The same workflow also builds the APT repository and publishes it under `/apt` on the same site
(GitHub Pages serves one upload at a time, so the two are always published together). It downloads
the `.deb` files of the five newest releases, writes the index with `scripts/build-apt-repo.sh` and
signs it with `APT_SIGNING_KEY`.

Keep that key safe: users trust it by its public half. If it is ever lost or replaced, commit the new
public key to `packaging/apt/tagcache.asc`, update the fingerprint in the installation page, and tell
users to download `tagcache.gpg` again; until they do, `apt update` reports a signature error for this repository.

## Client libraries

The **Publish client libraries** workflow is started by hand (Actions → Publish client libraries →
Run workflow) with a tick box per registry. Bump the version in the library's own manifest first.

| Registry | Library | Setup |
|---|---|---|
| npm (`tagcache-client`) | `sdk/javascript` | Secret `NPM_TOKEN`. npm requires two-factor approval to publish, so in practice run `npm publish --access public` in `sdk/javascript` and approve it in the browser |
| PyPI | `sdk/python` | No secret. On PyPI, add a "trusted publisher" for this repository, workflow `publish-sdks.yml`, environment `pypi` |
| crates.io | `sdk/rust` | Secret `CARGO_REGISTRY_TOKEN` |
| NuGet | `sdk/dotnet` | Secret `NUGET_API_KEY` |

Not automated yet:

- **Go** needs no registry. Tag the commit `sdk/go/vX.Y.Z` and `go get` finds it.
- **Java and Kotlin** (Maven Central) need a verified namespace and signed artifacts.
- **PHP** (Packagist) and **Swift** need their manifest at the root of a repository, so each needs a mirror repository.
- **Mojo** has no package registry.

## Checking the install commands

The **Verify install** workflow starts by itself when a release finishes (and can be run by hand:
Actions → Verify install → Run workflow). On fresh machines it runs the commands from the
[Installation](installation.md) page and then `scripts/verify-install.sh`, which checks the version,
that `bench_tcp` is there, and a put/get round trip against the running server. It covers:

- every archive on Linux (glibc and musl, x86_64 and ARM64), macOS (Intel and Apple Silicon) and Windows;
- `sudo apt install tagcache` from the APT repository (it waits for the repository to show the new version);
- the `.deb` on Ubuntu and the `.rpm` on AlmaLinux 9, both started through `systemctl`; the `.rpm` on Fedora;
- Alpine with the OpenRC service;
- `brew install aminshamim/tap/tagcache` on macOS and Linux, and `brew test`;
- the Docker image, pulled without signing in;
- `cargo install --git`.

A red job there means a documented command is broken for users, even though the release itself succeeded.

## Checks on every pull request

The **CI** workflow runs the server tests and a release build, builds and tests the dashboard,
builds this documentation site (which fails on a dead link), and checks the packaging scripts.
