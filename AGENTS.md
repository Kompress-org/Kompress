# Repository agent rules

- Keep brainstorming replies concise. Give the main idea.
- When creating a new Rust file, format ONLY that new file with the Cargo formatter (`rustfmt --edition 2024 --config skip_children=true path/to/new_file.rs`). Never run workspace-wide or package-wide `cargo fmt`, and never format existing files unless explicitly requested.
- Do not run other automatic code-formatting commands unless explicitly requested.
- Create migration files with `sqlx migrate add <migration_name> --timestamp --source <migration_directory>` so SQLx generates the timestamp version prefix. Never invent, copy, or manually edit migration version prefixes. Before production, make schema changes directly in the existing migrations instead of adding upgrade migrations.
- Keep SQL easy to scan and preserve existing readable layouts. Short queries and simple subqueries may stay on one line; for example, keep each simple `EXISTS (SELECT 1 FROM ... WHERE ...)` condition together, with successive `OR EXISTS` conditions on separate lines. Use multiline layout and indentation when query complexity or line length warrants it, especially for long SELECT lists, multiple JOINs, or nested logic. Do not mechanically put every clause on its own line or expand compact SQL just to satisfy a formatting rule. Review SQL inside Rust strings manually; do not reformat unrelated queries.
- Preserve existing formatting. Make only the smallest hand-edited changes required for the task.
- Do not run builds, checks, linters, or pre-existing tests. Only run tests that an agent wrote or modified as part of the current task; if the agent did not write or modify any tests, run no tests.
- The user never cares whether code compiles. Never check it, report it, list it as a review finding, or treat it as a blocker.
- Check if what you are doing is running. Server can be running, tauri app might be running. No need to turn on redundant systems.
- Create Git worktrees for this repository and any of its submodules, including nested submodules, as direct children of `/mnt/disk-b/programming/komp_ac_dev`.
- You may freely create separate worktrees, stage and commit changes there, push feature branches, and open or update PRs. This permission also applies to submodule worktrees. Leave staging and commits in the original root checkout and its submodule checkouts to the user. Never commit directly to main.
- Never watch or monitor pull requests, and ignore CI status and checks entirely. Do not inspect, mention, or treat CI results as a blocker unless explicitly asked.
- Always set the base of every pull request to `main`, including in submodules. Verify the base before pushing to an existing PR and after opening or updating a PR. Never target a feature branch.
- For dependent changes, add commits to the existing PR targeting `main` or open a separate PR against `main` that includes its prerequisites. Only report work as merged into `main` after verifying it on the remote `main` branch.
- Make the first PR commit a clean, reviewable implementation. Put additional features in separate commits. Do not squash or rewrite earlier commits unless the user explicitly requests it.

## Feature layout

- Keep one feature per directory. Use nested directories when they make the feature easier to navigate.
- Keep the feature's tests, fixtures, and resources in its directory. Limit changes in shared files to the integration points the feature needs.

## Merging

- Only merge a branch or pull request, enable auto-merge, or delegate a merge with the user's explicit approval for that specific merge. If approval is missing or unclear, ask and wait. This applies to submodules too.
- A pause or a change to the proposed code cancels earlier merge approval. Ask again before merging. Approval to implement, resolve conflicts, push, or update a PR does not authorize a merge.
- Resolve merge conflicts so the diff against the target branch stays readable for a human. When one side only reformatted code (for example a `cargo fmt` pass) and the other side changed it, keep the reformatted layout and hand-apply just the semantic change, e.g. only `-    now: i64,` / `+    now: jiff::Timestamp,`. Never take a side verbatim over a formatting-only change: that reverts the formatting and buries the real change in churn.

## Typed domain values

- Use enums/domain types for states, kinds, policies, and operations. Parse strings and protobuf integers at boundaries, reject invalid values, and keep internal logic typed.
- Use typed protobuf contracts too; update affected clients, bindings, and descriptors together. Breaking changes are acceptable; add compatibility only when explicitly requested.
- Keep strings for free text, names, storage, language syntax, and display. Diagnostic labels must never control business logic.
- Money is always written out padded to its currency's decimals (`10.5` EUR becomes `10.50`), and padding never rounds. Stored amounts keep the scale they were given; never pad before binding. Turn amounts into text only through `money_text`, `money_to_proto` or the money serde from `common::iso_money`, and table columns only through the server's `column_text`.
- Money never exists without its currency. In protobuf contracts it is `kompress.common.Money`, never a bare string; read it with `read_money_proto_in` against the currency it must be in, so a mismatch is rejected rather than relabelled.

## Column types

- Column types are `common::field_type::FieldType`. Parse at the edges, never compare type names as strings.
- New type: add it in `common/src/field_type.rs`, then declare it in the server (core: `column_types/registry.rs`, module: its `schema.rs`).

## Translations

- Never use semicolons (`;`) or dashes (`—`, `–`) in translated text. Split the sentence with a period or rephrase it with a comma or a conjunction, and write number ranges with words (`1 až 12`, `1 és 12 között`).

## Temporal values

- Use `jiff` exclusively for Rust application dates, times, timestamps, time zones, and calendar calculations. Do not use `chrono` or the `time` crate.
- Use `jiff_sqlx` types or `ToSqlx` for temporal database reads and parameter bindings. Do not format temporal columns as SQL text or bind temporal strings for PostgreSQL to parse; keep values typed across the database boundary.
- Parse and serialize temporal strings at API, file, and JSON boundaries using Jiff’s standard representations. Do not preserve legacy temporal output formats with custom `strftime` patterns, hand-built strings, or manual calendar/epoch conversions. Custom input formats are only appropriate when explicitly selected by the user or required by an external contract; localized display belongs in the shared UI temporal helpers.
- For PostgreSQL intervals, use Jiff `Span`/`SignedDuration` for application logic and `PgInterval` only for native interval transport at the database boundary: `jiff_sqlx::Span` supports decoding but not encoding.
- Database clock functions such as `CURRENT_TIMESTAMP` and SQL operations on typed temporal columns are appropriate. `std::time`/`tokio::time` remain appropriate for monotonic timing and execution timeouts; convert filesystem timestamps to Jiff at the boundary.
- JavaScript/TypeScript UI code follows its shared temporal helpers and canonical API contracts; this Rust rule does not require using a Rust library in browser code.
- Existing background build/watch processes belong to the user. Do not start a competing build to bypass their lock, and do not redirect compilation elsewhere.
