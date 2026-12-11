# sammy-deck

A desktop app for macOS and Windows, built with [Tauri 2](https://tauri.app), React and TypeScript. All application logic is Rust running inside the app; there is no server.

## Layout

```
src/               React + TypeScript frontend (Vite)
src/bindings.ts    Generated typed client for the Rust commands. Do not edit.
src-tauri/         Tauri shell: window, plugins, and the commands exposed to the frontend
crates/core/       Application logic, independent of Tauri
Cargo.toml         Cargo workspace (src-tauri + crates/*)
```

`src-tauri` is a thin bridge: a command takes its arguments, calls into `crates/core`, and returns the result. Keep logic in `crates/core` so it can be tested without the app.

## Requirements

- Rust 1.92 or newer (`rustup`)
- Node 24 and pnpm 11
- macOS: Xcode. Windows: Microsoft C++ Build Tools and WebView2.

## Commands

| Command | What it does |
| --- | --- |
| `pnpm install` | Install frontend dependencies |
| `pnpm tauri dev` | Run the app with hot reload |
| `pnpm tauri build` | Build the installer for the current platform |
| `cargo test --workspace` | Run Rust tests and regenerate `src/bindings.ts` |
| `pnpm bindings` | Regenerate `src/bindings.ts` only |
| `pnpm typecheck` | Type-check the frontend |

## Adding a command

1. Put the logic in `crates/core`, with tests.
2. Add a `#[tauri::command]` function in `src-tauri/src/lib.rs` that calls it, and list it in `collect_commands![...]`.
3. Run `pnpm bindings`, then call it from the frontend as `commands.yourCommand(...)`.

## Builds

Windows installers cannot be built on macOS. CI (`.github/workflows/ci.yml`) builds a universal macOS bundle and a Windows x64 installer on every push and attaches them to the workflow run. They are unsigned.
