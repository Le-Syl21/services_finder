# Changelog

## 0.3.0 (2026-12-25)

- **Offers the newer version.** When a release is out, a button says so at the top of the
  window. It downloads the program from GitHub, checks it against the SHA-256 GitHub gives,
  takes the place of the file and restarts. Nothing is installed without a click.

## 0.2.0 (2026-12-02)

- **About box** (`F1`, the title-bar menu or the list's context menu): version, the project
  page, the source code, the latest version and the Discord channel, all clickable. Ideas and
  bug reports are welcome on Discord (https://discord.gg/XrU23x4Uet) or as GitHub issues.
- Dependencies updated.

## 0.1.0 (2026-11-25)

First version.

- Lists every Win32 service and filters as you type across all columns (display name,
  service name, status, startup type, account, description, path). Several words must
  all match; `-word` excludes.
- Shield on services the current account cannot start or stop without administrator
  rights, padlock on protected services, both probed from Windows itself.
- Context menu: start, stop, restart, startup type (automatic, delayed, manual,
  disabled), open file location, copy names. Actions that need administrator rights
  ask UAC for that action only.
- `--list` prints the services and access rights as tab-separated text; `--do` runs one
  action.
- English and French. One native exe, no runtime.
