# Packaging Nyvox

Nyvox publishes two desktop installer formats:

- Windows: NSIS setup executable (`*-setup.exe`)
- macOS: Apple Silicon DMG (`*.dmg`)

Intel macOS builds are intentionally out of scope.

The platform-specific Tauri config files keep default packaging scoped:

- `src-tauri/tauri.windows.conf.json`: NSIS only
- `src-tauri/tauri.macos.conf.json`: DMG only

## Local builds

Run platform builds on the matching OS.

Both builds need the normal project toolchain plus CMake, because the Opus encoder dependency builds native code.

```powershell
pnpm package:windows
```

The Windows installer is written to:

```text
target/release/bundle/nsis/
```

```bash
pnpm package:mac
```

The macOS DMG is written to:

```text
target/aarch64-apple-darwin/release/bundle/dmg/
```

## CI

`.github/workflows/package.yml` builds both installer artifacts on tag pushes matching `v*` and on manual workflow dispatch. The macOS job is pinned to GitHub's `macos-26` arm64 runner so it does not build an Intel DMG.

The workflow currently uploads unsigned artifacts. Before a public release, configure platform signing and notarization:

- macOS: Developer ID signing and notarization credentials.
- Windows: code-signing certificate or signing service.

## Official guidance checked

- Tauri's Windows installer guide documents NSIS `-setup.exe` and MSI outputs. MSI generation is Windows-only, while NSIS is the better fit for a single setup executable.
- Tauri's DMG guide documents `tauri build --bundles dmg` on a Mac computer.
- Tauri's signing guides document macOS signing/notarization and Windows signing as release-distribution concerns.
