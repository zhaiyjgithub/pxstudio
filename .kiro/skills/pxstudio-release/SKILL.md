---
name: pxstudio-release
description: "Publish a PXStudio build to the GitHub release page of zhaiyjgithub/pxstudio: package and verify it for Windows or macOS, name the files with the version, sync and tag the repository, and create a draft release (tag, title, notes, files) or add another platform's files to an existing draft. Use when asked to release, upload a build to GitHub Releases, make a release draft, tag a version, or add the macOS or Windows package to a release."
---

# PXStudio release

Puts one platform's package on the GitHub release of a version, as a **draft**. The other platform is
added to the same draft later, from its own machine; the user publishes. Never publish, delete a
release or move a pushed tag unless the user asks for exactly that.

## Inputs

- **Version**: `version` in `nsh.json` (`1.0.0`); the tag is `v<version>`, the title `PXStudio <version>`.
  Ask before releasing a version whose tag already exists with other files.
- **Platform**: the machine's own (Windows packages on Windows, macOS on macOS).

## 1. Build and verify the package

Windows (README "Windows build"; Inno Setup 6 for the installer):

```powershell
scripts\package-windows.ps1     # .nsh\out\PXStudio\, PXStudio.zip, PXStudio-setup.exe
scripts\verify-windows.ps1      # quit PXStudio first (single instance)
```

macOS:

```sh
scripts/package-macos.sh        # .nsh/out/PXStudio.app
scripts/verify-macos.sh
```

Stop if verification fails. The `nsh` CLI must be the version `nsh-core` pins in `ext/*/Cargo.toml`
(an older CLI links a second nsh-core).

## 2. Name the files

`PXStudio-<version>-<platform>-<arch>[-setup].<ext>`, in `.nsh/out` (ignored by git):

| Platform | Files |
| --- | --- |
| Windows x64 | `PXStudio-<version>-windows-x64-setup.exe` (from `PXStudio-setup.exe`), `PXStudio-<version>-windows-x64.zip` (from `PXStudio.zip`) |
| macOS | `PXStudio-<version>-macos-arm64.zip` (`ditto -c -k --keepParent PXStudio.app ...`; `universal` instead of `arm64` for a universal build) |

Record each file's SHA-256 (`Get-FileHash -Algorithm SHA256`, `shasum -a 256`).

## 3. Release notes

Write them to `.nsh/out/release-notes-<version>.md`, in Chinese (the README's language): one line on what
PXStudio is; a download table (platform, file, what it is) with a row "(待上传)" for a platform not uploaded
yet; per-platform notes; the SHA-256 lines in a `text` block. Windows notes to keep: unsigned, so
SmartScreen asks ("更多信息" → "仍要运行"); real hardware needs WinUSB bound to the device (present where
DSView or PXTOOL was installed, else Zadig; the demo device needs nothing); one instance at a time.
Write the file as UTF-8 without a BOM.

## 4. Sync, then tag

The tag must point at the commit the package was built from, on the remote.

```sh
git fetch origin
git status -sb                       # ahead / behind
```

- Behind with local commits that were never pushed: `git rebase origin/main`, then check the incoming
  commits do not change what was packaged (`git diff <built commit> HEAD --stat`); if they touch the app
  (`App.tsx`, `src/`, `ext/`, `core/`, `nsh.json`), package again.
- Push with a plain `git push origin main` (never force). Ask the user first unless they asked to push or
  to set the tag.
- Tag only when `v<version>` does not exist (`git ls-remote --tags origin`):
  `git tag -a v<version> -m "PXStudio <version>" HEAD` and `git push origin v<version>`.

No git identity is configured on the Windows machine: pass the repository's own
(`git -c user.name=JerryY -c user.email=yuanji.zhai@outlook.com ...`) instead of changing the config.

## 5. Draft release

GitHub CLI, logged in as the repository's owner (`gh auth status`; else the user runs `gh auth login`).
After `winget install GitHub.cli` an open terminal does not see it: refresh `PATH` or open a new one.

First platform (creates the draft):

```sh
gh release create v<version> --draft --verify-tag --title "PXStudio <version>" \
  --notes-file .nsh/out/release-notes-<version>.md <file> <file>
```

Another platform, to the existing draft (`gh release list` shows it as Draft):

```sh
gh release upload v<version> <file>
gh release edit v<version> --notes-file .nsh/out/release-notes-<version>.md   # notes with its row and hashes
```

For the second platform, start the notes from the draft's (`gh release view v<version> --json body`) so the
first platform's rows and hashes stay.

## 6. Check what GitHub has

```sh
gh release view v<version> --json tagName,name,isDraft,body,assets
```

`isDraft` is true; each asset is `uploaded` and its `digest` (`sha256:...`) equals the local hash; the body
equals the notes file. A draft's link is `.../releases/tag/untagged-...` until it is published: that is
normal. PowerShell may print the Chinese body garbled; compare it as a string (`[Console]::OutputEncoding`
UTF-8) rather than by eye.

## Report

The draft's link (`https://github.com/zhaiyjgithub/pxstudio/releases`), the tag and its commit, each file
with its size and hash, whether anything was pushed or rebased, and what is left (the other platform,
publishing).
