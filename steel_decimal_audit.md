# steel_decimal audit — 2026-10-25

## Correct — verified in the tree

1. All five API paths exist and match. `check_script` at whitelist.rs:280, `register_all` at three call sites, `Precision::of` at execution.rs:93 and client_runtime.rs:179, `Precision::apply` via `round_result`, and every `ScriptDecimal` method in use.

2. No Rust reference to any removed 1.x item. The only `TypeConversionError` is a local `ExecutionError` variant, not the library's `TypeConverter`.

3. `DECIMAL_FUNCTIONS` is literally `LazyLock::new(steel_decimal::FunctionRegistry::get_function_names)` — identical by construction.

4. `MATH_OPERATIONS` is 24 names: 4 arithmetic + 5 advanced + 3 trig + 5 comparison + 5 utility + 2 financial. Missing exactly the 9 the claim lists. Total 33.

5. One `steel-core 0.8.2` in the lock, pinned `=0.8.2` with `custom-hash` in the library's Cargo.toml.

6. Blanket impls confirmed at steel-core rvals.rs:371 (`IntoSteelVal for T: CustomType + 'static`) and :413 (`FromSteelVal for T: CustomType + Clone + 'static`).

8. `+ - * /` absent from all allow-lists, with the test at whitelist.rs:429.

9. `validate_script_is_read_only` called at post.rs:61 and posting_templates/script.rs:55; whitelist at post.rs:118.

10. `script_number` takes only `IntV` + `ScriptDecimal` custom. Library's `number_argument` additionally takes `BigNum`, rationals, and decimal text.

12. `DecimalEngine` has only `register_value(SteelVal)` — no closure registration.

13. `Precision::apply` accepts `ScriptDecimal` customs and rejects every other custom. Money survives via `round_result`'s early return.

14. No cargo/rustc/watch processes visible.

## Wrong

- "**only four** `use steel_decimal` lines" — there are **five**: money.rs:8, client_runtime.rs:10, execution.rs:8, functions.rs:390 (inline), validation.rs:4.

- "**get-precision appears once** in the entire repo" — it appears **three times** in validation.rs: line 931 (match arm), lines 1483–1484 (tests). Plus once as the string literal in steel-decimal's registry.rs:56.

## Partially wrong

- Claim 7: the README/CHANGELOG observations are correct, but "**uncommitted**" is wrong — `git diff HEAD` in steel-decimal is empty and `git status` is clean. The removal is already committed.

## Inferred claims

All reasonable as code-reading conclusions. Not confirmed or refuted without running code.

## Walking back (confirmed honest)

- "Recompiles per row, big unused win" — plausible upside, not measured.
- "The rational example was wrong" — correct, `(/ 1 3)` is unreachable in a sandboxed script.
- "FRONTEND_LOCK is unverified" — needs a concurrency test under spawn_blocking.
- "web/ placeholder is stale" — unverified.
- "Editor list is a fourth copy" — it's a curated subset, not a mirror.
