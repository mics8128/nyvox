# Nyvox UI

React + Vite frontend for the Nyvox Tauri shell. Two HTML entries map to the two Tauri windows.

## Entries

| Entry | Tauri window | Mount | Root component |
|---|---|---|---|
| `index.html` | `main` (settings) | `src/main.tsx` | `src/settings/SettingsApp.tsx` |
| `hud.html` | `hud` (overlay) | `src/hud-main.tsx` | `src/hud/HudRoot.tsx` |

Both are declared as Vite `build.rollupOptions.input` so `pnpm build` emits two bundles.

## Layout

```
src/
├─ global.css            shared tokens; body.hud-body is transparent
├─ lib/
│  ├─ types.ts           UiSettings / UiDiagnostics / SessionEventPayload (mirror Rust DTOs)
│  └─ api.ts             invoke wrappers for every Tauri command
├─ settings/
│  ├─ SettingsApp.tsx    loads settings; routes onboarding vs shell
│  ├─ SettingsShell.tsx  sidebar + content
│  ├─ OnboardingWizard.tsx
│  ├─ components.tsx     Section / Card / Field / StatusBadge
│  └─ sections/          one file per sidebar section
└─ hud/
   ├─ HudRoot.tsx        listens to `session-event`, renders pill / recovery card
   ├─ debugFixture.ts    DEV-only; see below
   └─ hud.css
```

## HUD debug fixture

The HUD reflects only real session events. To inspect HUD visuals without a
running capture pipeline, run the dev server and open the HUD entry with
`?debug=1`:

```
pnpm dev    # then load http://localhost:1420/hud.html?debug=1
```

`src/hud/debugFixture.ts` is **dynamically imported behind `import.meta.env.DEV`**,
so it is dead-code-eliminated from production builds (verify: no `debugFixture`
chunk under `dist/`). Never wire fixtures through a Tauri command.
