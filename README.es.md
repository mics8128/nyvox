<div align="center">

# 🎙️ Nyvox

### Pulsa un atajo → habla → tu texto aparece en el cursor, en cualquier app.

**La capa de voz a texto rápida, privada y sin concesiones para todo tu escritorio.**

[English](./README.md) · [繁體中文](./README.zh-TW.md) · [简体中文](./README.zh-CN.md) · [日本語](./README.ja.md) · [한국어](./README.ko.md) · Español

![status](https://img.shields.io/badge/status-MVP-orange)
![platform](https://img.shields.io/badge/platform-macOS%20primary%20%7C%20Windows%20in%20progress-000000)
![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-1.85+-CE412B?logo=rust&logoColor=white)
![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=white)
![license](https://img.shields.io/badge/license-MIT-green)

</div>

---

## Qué es Nyvox

Nyvox convierte tu voz en texto **en cualquier lugar del escritorio**. Mantén pulsado un atajo, habla, y el texto reconocido se escribe directamente en el campo donde está tu cursor: tu editor, tu navegador, tu chat, tu terminal. Sin cambiar de ventana ni copiar y pegar.

Está **diseñado pensando primero en CJK**: donde la mayoría de las herramientas de dictado tratan el chino/japonés/coreano como algo secundario, Nyvox hace del dictado mixto chino-inglés (中英混打) una experiencia de primera clase y *fiel*, y nunca reescribe las palabras que realmente dijiste.

Por dentro está diseñado como una herramienta seria: un **núcleo en Rust** con una carcasa **Tauri + React**, donde el reconocimiento, la detección de actividad de voz (VAD), la inserción de texto y el almacenamiento de ajustes son todos *traits* intercambiables. Cambia el motor de reconocimiento o añade una plataforma sin tocar el núcleo.

- ⚡ **Instantáneo** — los parciales en streaming aparecen mientras hablas; el texto llega en cuanto te detienes.
- 🀄 **CJK fiel / 中英混打** — normalización automática Tradicional⇄Simplificado (solo la forma del carácter — 軟件 sigue siendo 軟件), espaciado limpio entre chino y caracteres latinos/números (`82% 中文`) y puntuación de ancho completo opcional. Corrige el espaciado y la escritura, nunca tu redacción.
- 🛟 **Nunca pierde tus palabras** — el texto reconocido *nunca* se descarta en silencio. Si la inserción falla, se conserva con copiar / reintentar en un toque.
- 🎯 **Inserta donde quieres** — inserción directa por eventos de teclado en el cursor; nunca escribe en su propia ventana de ajustes.
- 🔒 **Privado por defecto** — tu clave API vive en el Llavero de macOS, tú eliges el endpoint de reconocimiento y el audio original se descarta tras el reconocimiento.
- 🌍 **Habla tu idioma** — toda la interfaz está localizada en **English, 繁體中文, 简体中文, 日本語, 한국어 y Español**, siguiendo el idioma del sistema con anulación manual.
- 🪶 **No estorba** — un HUD flotante aparece solo durante una sesión de voz; el resto del tiempo Nyvox vive discreto en la barra de menús.

## Diseñado para CJK · 中英混打

Esta es la ventaja diferencial. Las herramientas de dictado pensadas para prosa en inglés gestionan mal el code-switching: eliminan el espacio entre 中文 y el inglés, dejan puntuación de ancho medio en frases en chino o «amablemente» cambian tu vocabulario por una variante regional. Nyvox trata la salida CJK fiel como una tarea de primera clase:

- **Tradicional ⇄ Simplificado fiel** — normalización de la forma del carácter con la desambiguación adecuada (头发 → 頭髮 frente a 发现 → 發現), impulsada por OpenCC. Cambia la *escritura*, nunca la *palabra*: di 軟件 y obtienes 軟件, incluso en modo Tradicional; Nyvox nunca sustituye 軟件/視頻→影片 a tus espaldas.
- **Espaciado CJK ↔ latino** — el espacio que escribirías a mano se inserta automáticamente: `用了 GPT 之後`, `82% 中文`, `C++ 很快`.
- **Puntuación de ancho completo (opcional)** — convierte `,。?` a sus formas de ancho completo solo en contexto chino, dejando intactos `3.14`, `12:30` y `Backbone.js`.
- **Escritura de salida como ajuste** — Desactivada / Tradicional / Simplificado, con valor predeterminado según la configuración regional de la interfaz; independiente del idioma de reconocimiento.
- **CJK primero, no solo chino** — el chino incorpora hoy estas reglas; el japonés y el coreano son configuraciones regionales de UI/reconocimiento de primera clase que **pasan sin modificarse** (sin reescrituras adivinadas de escritura/espaciado/honoríficos) hasta que se añadan reglas revisadas por hablantes nativos.

> Principio fundamental: **la entrada de voz es fiel.** Nyvox corrige el espaciado, la forma de la escritura y el ancho de la puntuación; nunca reescribe en silencio las palabras que dijiste.

## Cómo funciona

```mermaid
flowchart LR
    HK([Atajo global]) --> CAP[Captura de micrófono<br/>cpal · VAD]
    CAP --> ENG[Motor de reconocimiento<br/>compatible con OpenAI<br/>SSE streaming / batch]
    ENG --> POST[Posprocesado<br/>puntuación · idioma]
    POST --> OUT{Salida}
    OUT -->|auto-insert primary| CG[CGEvent / native input<br/>insertar en el cursor]
    OUT -->|explicit recovery| CB[copiar / retry paste<br/>recuperación por portapapeles]
    CAP -. nivel/estado .-> HUD[[HUD flotante]]
    ENG -. parcial .-> HUD
```

## Lo destacado

| | |
|---|---|
| 🧩 **Núcleo modular** | Motor de reconocimiento, VAD, inserción de texto y almacenamiento de ajustes son traits intercambiables; la lógica independiente de plataforma vive en `nyvox-core`. |
| 🔌 **Reconocimiento conectable** | El MVP usa reconocimiento en la nube compatible con OpenAI (SSE streaming, con fallback automático a batch si el SSE es débil); el reconocimiento en el dispositivo (Whisper.cpp, etc.) es una vía planificada. |
| ⌨️ **Atajos flexibles** | Combinaciones en todas las plataformas; en macOS también puedes usar un único **Command derecho / Option derecho / Control derecho** como tecla de pulsar para hablar. La validación al capturar bloquea combinaciones inseguras o propensas a errores. |
| 🖥️ **Adaptadores de plataforma** | macOS usa inserción directa por Accessibility / CGEvent; Windows usa la ruta SendInput Unicode (en progreso). |
| 🛡️ **A prueba de fallos** | La detección de entrada segura y los fallos de inserción conservan tu texto y lo encaminan a una tarjeta de recuperación del HUD (copiar / reintentar ⌘V con aislamiento de guardado-restauración del portapapeles). |
| 🪟 **HUD flotante** | Una ventana sin bordes y siempre encima que aparece solo durante una sesión, mostrando el nivel de audio en vivo y el texto reconocido. |
| 🀄 **Salida CJK fiel** | OpenCC Tradicional⇄Simplificado (solo la forma, nunca la redacción), espaciado automático CJK↔latino y puntuación de ancho completo opcional en contexto chino — la ventaja del 中英混打 que la mayoría de las herramientas de dictado pasan por alto. |
| 🌍 **Interfaz en seis idiomas** | English, 繁體中文, 简体中文, 日本語, 한국어 y Español — incluido el elemento de la barra de menús — siguiendo el idioma del sistema con anulación manual. |
| 🧭 **Permisos guiados** | La incorporación interactiva lanza el aviso del sistema, añade Nyvox a la lista y abre directamente el panel de privacidad correspondiente. |

## Arquitectura

```
nyvox/
├── crates/
│   ├── nyvox-core/            # Núcleo independiente de plataforma: audio, VAD, engine trait, insertion, session, settings, post-processing
│   ├── nyvox-engine-openai/   # Motor de reconocimiento compatible con OpenAI (SSE streaming + batch fallback)
│   └── nyvox-platform-macos/  # Adaptador macOS: inserción CGEvent, sondeo/solicitud de permisos, aislamiento de portapapeles, micrófono
├── src-tauri/                 # Carcasa Tauri: comandos IPC, capture runtime, ciclo de vida del HUD, atajo global, barra de menús
├── ui/                        # Frontend React 19: HUD flotante + ajustes en barra lateral + asistente de incorporación + catálogo i18n
└── openspec/                  # Fuente de verdad spec-driven: contratos de capacidades y cambios
```

**Stack:** Rust 1.85 · Tauri 2 · React 19 · TypeScript · Vite · cpal (audio) · reqwest (HTTP/SSE)

## Empezar a desarrollar

### Requisitos

- macOS (Apple Silicon o Intel) + Xcode Command Line Tools
- Rust ≥ 1.85 · Node ≥ 20 (24 recomendado) · pnpm ≥ 10

### Instalar y ejecutar

```bash
pnpm install          # instala @tauri-apps/cli y las dependencias del frontend (workspace)
pnpm tauri dev        # lanza Nyvox (HMR del frontend + recompilación automática de Rust)
```

### Empaquetar

```bash
pnpm tauri build      # genera .app / .dmg en src-tauri/target/release/bundle/
```

### Verificar

```bash
cargo test --workspace        # pruebas de Rust
cargo clippy --workspace      # lint (sin warnings)
pnpm --dir ui build           # comprobación de tipos + build del frontend
openspec validate --strict    # validación de contratos spec
```

## Permisos de macOS

| Permiso | Propósito | Necesario |
|---------|-----------|-----------|
| **Micrófono** | Capturar tu voz | Obligatorio |
| **Accesibilidad** | Insertar texto en la app activa vía CGEvent | Obligatorio para auto-insert (no para solo-portapapeles) |
| **Monitorización de entrada** | Atajos de bajo nivel (p. ej. activación con un modificador derecho) | Solo para combinaciones de bajo nivel |

La incorporación dentro de la app te guía para concederlos: el botón lanza el aviso del sistema **y añade Nyvox a la lista** — solo tienes que activar el interruptor (sin arrastrar y soltar en macOS moderno).

> **Consejo de desarrollo:** `tauri dev` ejecuta un binario con firma ad-hoc, así que el permiso de Accesibilidad se restablece en cada recompilación. Lo más fácil es añadir tu **terminal** a Accesibilidad y lanzar `pnpm tauri dev` desde ella (el proceso hijo hereda el permiso estable de la terminal). El comportamiento normal de Nyvox es auto-insert primero; el portapapeles solo se usa como recuperación explícita de copiar/reintentar.

## Privacidad

- Tu clave API se guarda en el **Llavero de macOS** (release) / un archivo local (dev), nunca en ajustes en texto plano.
- El audio se envía al endpoint compatible con OpenAI **que tú configuras**; la interfaz muestra siempre un host de endpoint saneado.
- El audio original **no** se conserva por defecto; el diagnóstico nunca contiene audio original, la clave API ni el contenido de la app de destino.

## Estado del proyecto

La ruta principal del MVP (atajo → grabar → reconocimiento en streaming → insertar en el cursor) tiene **macOS** como plataforma de lanzamiento principal; Windows tiene soporte parcial de adaptador/runtime pero aún necesita una validación de compatibilidad. **No-objetivos (esta fase):** InputMethodKit, reconocimiento en el dispositivo, edición preview-first, inserción multisegmento.

## Desarrollo spec-driven

La fuente de verdad del comportamiento es `openspec/`. Cada capacidad tiene un contrato de comportamiento (spec), y cada cambio sigue proposal → design → tasks → specs delta, archivado en `openspec/specs/` tras la fusión.

## Documentación

- [Arquitectura](./ARCHITECTURE.md)
- [Hoja de ruta](./ROADMAP.md)
- [Contratos de capacidades y cambios de OpenSpec](./openspec/)

## Licencia

[MIT](./Cargo.toml)
