# AGENTS.md

Repository guide for agentic coding tools working in `/mnt/d/Project/jvmsense3`.

## 1. Repository overview

- This repository is a mixed Rust + TypeScript workspace.
- Root crate: `jvmsense3` (`Cargo.toml` at repo root).
- Rust workspace members:
  - `.`
  - `desktop/jvmsense3-tauri-client/src-tauri`
- Desktop app:
  - `desktop/jvmsense3-tauri-client`
  - Svelte 5 + Vite + TypeScript + Tailwind CSS v4
  - Tauri 2 Rust bridge in `src-tauri`
- Backend service:
  - `backend/jvmsense3-cloudflare-worker`
  - Cloudflare Workers + Wrangler + TypeScript

## 2. Rule files discovered

- No repository-level `AGENTS.md` existed before this file was created.
- No `.cursorrules` file was found.
- No files were found under `.cursor/rules/`.
- No `.github/copilot-instructions.md` file was found.

If new Cursor or Copilot instruction files are added later, update this document to mirror them.

## 3. Working assumptions for agents

- Prefer minimal, surgical changes.
- Match existing patterns in the nearest file before introducing a new style.
- Do not invent new tooling when the repo already has a clear command path.
- Keep Rust, desktop frontend, Tauri bridge, and worker concerns separated.
- Preserve user-facing Chinese copy when editing adjacent UI text.

## 4. Build, check, lint, and test commands

### 4.1 Root Rust workspace

Run from repo root unless noted otherwise.

- Build root crate:
  - `cargo build`
- Build entire workspace:
  - `cargo build --workspace`
- Format Rust:
  - `cargo fmt --all`
- Check formatting only:
  - `cargo fmt --all -- --check`
- Typecheck / compile without artifacts:
  - `cargo check --workspace`
- Run Clippy:
  - `cargo clippy --workspace --all-targets --all-features`
- Run all Rust tests:
  - `cargo test --workspace`

### 4.2 Running a single Rust test

Rust tests are currently the main automated tests discovered in this repo.

- Run tests matching a substring:
  - `cargo test random_java_class_name_should_keep_simple_name_suffixes_in_generated_names`
- Run a single exact unit test in the library target:
  - `cargo test --lib random_java_class_name_should_keep_simple_name_suffixes_in_generated_names -- --exact`
- Run tests in one module/file by name filter:
  - `cargo test random_java_name`
  - `cargo test class_loader_native_methods::memory`

Known inline Rust test locations observed during analysis:

- `src/random_java_name.rs`
- `src/class_loader_native_methods/memory.rs`
- `src/class_loader_native_methods/resources.rs`

### 4.3 Desktop frontend (`desktop/jvmsense3-tauri-client`)

Run commands from `desktop/jvmsense3-tauri-client`.

- Install dependencies:
  - `npm install`
- Start Vite dev server:
  - `npm run dev`
- Kill the desktop dev port helper:
  - `npm run dev:kill-port`
- Typecheck / Svelte validation:
  - `npm run check`
- Production frontend build:
  - `npm run build`
- Preview built frontend:
  - `npm run preview`
- Run Tauri desktop app in development:
  - `npm run tauri:dev`
- Build Tauri desktop app:
  - `npm run tauri:build`

Notes:

- `npm run build` runs `tsc -p tsconfig.json && vite build`.
- `npm run check` runs `svelte-check --tsconfig ./tsconfig.json`.
- Tauri config runs `npm run dev` before dev and `npm run build` before build.
- Vite dev server is pinned to `127.0.0.1:1420`.

### 4.4 Desktop frontend single-test status

- No JS/TS test runner script was found in the desktop `package.json`.
- No Vitest/Jest/Playwright/Cypress test suite was discovered for this package.
- Do not claim a single frontend test command exists unless you add and configure one.
- Current validation command for frontend-only changes is:
  - `npm run check`

### 4.5 Tauri Rust bridge (`desktop/jvmsense3-tauri-client/src-tauri`)

Run from `desktop/jvmsense3-tauri-client/src-tauri` when validating bridge-only Rust changes.

- Build:
  - `cargo build`
- Check:
  - `cargo check`
- Format:
  - `cargo fmt`
- Lint:
  - `cargo clippy --all-targets --all-features`
- Test:
  - `cargo test`

### 4.6 Cloudflare Worker backend (`backend/jvmsense3-cloudflare-worker`)

Run from `backend/jvmsense3-cloudflare-worker`.

- Install dependencies:
  - `npm install`
- Local worker dev server:
  - `npm run dev`
- Deploy worker:
  - `npm run deploy`
- Generate Wrangler types:
  - `npm run typegen`
- Apply local D1 migrations:
  - `npm run d1:migrate:local`
- Apply remote D1 migrations:
  - `npm run d1:migrate:remote`

### 4.7 Cloudflare Worker single-test status

- No automated test script was found in the worker `package.json`.
- No worker-specific test files were discovered during analysis.
- The package currently relies on strict TypeScript plus Wrangler workflows rather than a configured unit test runner.

## 5. Recommended validation by area

### Rust root changes

Use this sequence:

1. `cargo fmt --all -- --check`
2. `cargo check --workspace`
3. `cargo clippy --workspace --all-targets --all-features`
4. `cargo test --workspace`

### Desktop Svelte/TypeScript changes

Use this sequence from `desktop/jvmsense3-tauri-client`:

1. `npm run check`
2. `npm run build`

If the change also touches Tauri Rust bridge code, additionally run:

3. `cargo check` in `src-tauri`
4. `cargo test` in `src-tauri` if bridge behavior changed

### Worker backend changes

Use this sequence from `backend/jvmsense3-cloudflare-worker`:

1. `npm install` if dependencies changed
2. `npm run typegen` if Wrangler bindings or config changed
3. `npx tsc -p tsconfig.json --noEmit`
4. `npm run dev` for local smoke validation when endpoint behavior changes

## 6. Code style guidelines

### 6.1 General

- Follow the style already present in the touched area.
- Prefer explicit, readable code over clever compression.
- Keep modules focused; extract helpers when logic branches repeatedly.
- Use guard clauses and early returns instead of deeply nested conditionals.
- Avoid unrelated refactors while fixing a targeted issue.

### 6.2 Imports and module organization

- Group imports by source:
  1. external packages
  2. blank line
  3. internal `$lib` imports or local modules
- Keep type-only imports explicit where supported:
  - `import type { QueryClient } from '@tanstack/svelte-query';`
- In Rust, group `std` imports first, then third-party crates, then local modules.
- Preserve curated re-export patterns in `src/lib.rs` and `src/app.rs`.

### 6.3 Formatting

- Rust uses standard rustfmt formatting with 4-space indentation.
- TypeScript/Svelte files use 2-space indentation.
- Use semicolons in TS/Svelte code.
- Use single quotes in TS/Svelte unless the surrounding file clearly differs.
- Keep lines readable; split long object literals and function arguments across lines.

### 6.4 Naming conventions

- Rust:
  - modules/functions/variables: `snake_case`
  - types/traits/enums: `PascalCase`
  - constants: `SCREAMING_SNAKE_CASE`
- TypeScript/Svelte:
  - variables/functions: `camelCase`
  - classes/components/types/interfaces: `PascalCase`
  - constants and storage keys: `SCREAMING_SNAKE_CASE`
- Match existing API field casing instead of normalizing wire formats blindly.
- Backend and desktop payloads intentionally use snake_case in many serialized fields.

### 6.5 Types and data modeling

- Prefer explicit interfaces, structs, and DTOs over ad-hoc dictionaries.
- Keep request/response payload shapes named and close to the integration boundary.
- Use strict TypeScript assumptions; both TS configs enable `strict: true`.
- Avoid `any`, `@ts-ignore`, and loose casts.
- If a cast is unavoidable at a boundary, keep it narrow and local.
- In Rust, use typed structs and enums instead of passing raw JSON strings around unless persistence or transport requires it.

### 6.6 Error handling

- Do not swallow errors silently.
- In Rust root and bridge code, prefer `anyhow::Result`, context-rich propagation, and dedicated error helpers.
- In the worker, use explicit typed errors such as `HttpError` for request failures.
- In TypeScript frontend code, throw `Error` with actionable user-facing messages when request or validation work fails.
- Use defensive parsing for external inputs and storage reads.
- Keep catch blocks purposeful; cleanup plus fallback is acceptable, silent failure is not.

### 6.7 Svelte 5 and frontend patterns

- This codebase uses Svelte 5 runes and `.svelte.ts` modules.
- Prefer `$state`, `$props`, and class-based stores/workflows when extending existing frontend logic.
- Keep lifecycle cleanup functions returned from `onMount` when listeners are registered.
- When mutating array-backed state, follow existing reassignment patterns so reactivity updates reliably.
- Reuse `$lib` alias imports instead of deep relative paths.

### 6.8 Rust patterns

- Keep `main.rs` thin; push logic into library modules.
- Co-locate unit tests under `#[cfg(test)] mod tests` in the same file when practical.
- Preserve explicit public re-export surfaces in top-level modules.
- Keep platform-specific code isolated behind module boundaries such as Windows-native or Tauri bridge layers.

### 6.9 Cloudflare Worker patterns

- Preserve explicit environment binding interfaces.
- Keep route handling readable and explicit.
- Validate request payloads before database or storage work.
- Prefer small helpers for repeated response, auth, validation, and storage logic.
- Maintain compatibility with Wrangler configuration in `wrangler.jsonc`.

## 7. Files and areas to inspect before changing code

- Root Rust API surface: `src/lib.rs`, `src/app.rs`
- Desktop entry points: `desktop/jvmsense3-tauri-client/src/App.svelte`, `src/main.ts`
- Desktop stores/workflows: `desktop/jvmsense3-tauri-client/src/lib/stores/*.svelte.ts`, `src/lib/features/**/workflow.svelte.ts`
- Tauri bridge: `desktop/jvmsense3-tauri-client/src-tauri/src/lib.rs`
- Worker entry point: `backend/jvmsense3-cloudflare-worker/src/index.ts`

## 8. Agent reminders

- Verify commands from the correct subdirectory before reporting success.
- Be explicit when a test command does not exist in this repo.
- For single-test execution, prefer Rust test filters because that is the only clearly configured test surface today.
- Update this file when new tooling, test runners, or rule files are introduced.
