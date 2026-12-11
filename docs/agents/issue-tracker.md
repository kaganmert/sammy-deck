# Issue tracker: Local Markdown

Issues and specs for this repo live as markdown files in `.scratch/`.

## Issue IDs

Every issue has an ID of the form `SYK-NN`: `SYK-01`, `SYK-02`, and so on.

- The sequence is **global to the repo**, not per feature. To get the next ID, find the highest `SYK-` number in any filename under `.scratch/*/issues/` and add one. The first issue is `SYK-01`.
- Zero-pad to two digits (`SYK-07`); after `SYK-99` continue with `SYK-100`.
- An ID is never reused or renumbered, even when its issue is closed as `wontfix`.

This replaces the per-feature `<NN>-<slug>.md` numbering that skills such as `/to-tickets` and `/wayfinder` describe for local files. Wherever a skill says `NN`, use the `SYK-NN` ID.

## Conventions

- One feature per directory: `.scratch/<feature-slug>/`
- The spec is `.scratch/<feature-slug>/spec.md`
- Implementation issues are one file per ticket at `.scratch/<feature-slug>/issues/SYK-NN-<slug>.md`, never a single combined tickets file. When publishing several tickets at once, assign IDs in dependency order (blockers first).
- The first line of each issue file is its title: `# SYK-NN: <task title>`
- Triage state is recorded as a `Status:` line near the top of each issue file (see `triage-labels.md` for the role strings)
- Blocking is recorded as a `Blocked by: SYK-NN, SYK-NN` line near the top
- Comments and conversation history append to the bottom of the file under a `## Comments` heading

## Branches and pull requests

- One branch per issue, named `feature/SYK-NN` (for example `feature/SYK-01`), cut from `master`. Use the `feature/` prefix for every issue, whatever its type.
- The pull request title is `SYK-NN: <task title>`, using the title from the issue file (for example `SYK-01: Add deck list screen`).
- Don't implement an issue on `master` or on another issue's branch. If you are asked to implement `SYK-NN` and are not on `feature/SYK-NN`, create or switch to it first.

## When a skill says "publish to the issue tracker"

Create a new file under `.scratch/<feature-slug>/` (creating the directory if needed), with the next `SYK-NN` ID if it is an issue.

## When a skill says "fetch the relevant ticket"

Read the file at the referenced path, or find it by ID: `SYK-NN` is the file matching `.scratch/*/issues/SYK-NN-*.md`. On a `feature/SYK-NN` branch, the relevant ticket is that issue, and its spec is the `spec.md` in the same feature directory.

## Wayfinding operations

Used by `/wayfinder`. The **map** is a file with one **child** file per ticket.

- **Map**: `.scratch/<effort>/map.md` (the Notes / Decisions-so-far / Fog body).
- **Child ticket**: `.scratch/<effort>/issues/SYK-NN-<slug>.md`, taking the next ID from the repo-wide sequence, with the question in the body. A `Type:` line records the ticket type (`research`/`prototype`/`grilling`/`task`); a `Status:` line records `claimed`/`resolved`.
- **Blocking**: a `Blocked by: SYK-NN, SYK-NN` line near the top. A ticket is unblocked when every file it lists is `resolved`.
- **Frontier**: scan `.scratch/<effort>/issues/` for files that are open, unblocked, and unclaimed; lowest ID wins.
- **Claim**: set `Status: claimed` and save before any work.
- **Resolve**: append the answer under an `## Answer` heading, set `Status: resolved`, then append a context pointer (gist + link) to the map's Decisions-so-far in `map.md`.
