# Exchange rates and pricing in client/: gaps and things to check

Status is updated as work finishes. Nothing here is verified on screen until it says so.

Where the code lives:
- Exchange rates: main checkout. Your staged port, plus newer unstaged edits on top.
- Pricing: worktree `../komp_ac-pricing`, branch `tui-pricing`. It holds its own older copy of the exchange-rate code so it compiles. When main is committed, the worktree needs main merged in, taking main's rates code.

## Read this first: rows are not filled automatically

I told you the server would fill waiting rows by itself after an import. It doesn't, on purpose.

Each proof stores `selected_by_user_id` as `NOT NULL`, so a real person stands behind every rate, and the ECB import has no user. A background fill would need a fake user or a weaker proof. Instead, the rate arrives the next day, the healthcheck lists the waiting rows, and someone runs "Convert rows that now have a rate". That person is recorded on the proof.

If you want it fully automatic, decide who a background conversion is recorded as. The rest can then be added on top.

## Decisions to check

| Decision | Why | Check |
|---|---|---|
| Save with no rate chosen and a missing rate: row is stored, converted value and proof empty | You: "we wait for the proper rate" | Is that right for every table? |
| Waiting rows are converted by a person from `:healthcheck` once the rate exists | Every proof names a person, see above | OK, or do you want automatic? |
| Edit where the rate is now missing: old converted value is cleared | A stale number is worse than an empty one | OK? |
| Once filled, a value never changes on its own | Proof stays stable | OK? |
| Save with an explicitly chosen rate that is missing: error, nothing kept | The accountant asked for that rate | OK? |
| `g+r` and `:save-rate` removed. `choose_rate` (`g+r`) opens the rate screen; the next normal save uses the choice | You: save saves what is there. Without this nothing opens the rate screen | Is a key on the converted field the way you want? |
| "Choose rate" dialog stays only for accounting postings | A posting can't wait for a rate | OK? |

## Constraints from you

Correctness and transparency come first. Anything missing goes into a healthcheck the user can manage, and the user can correct things by hand.

The TUI has no healthcheck today, only provider health in client-gui2. Planned, as small as possible:
- `:healthcheck` opens a tui-pages picker listing rows waiting for a rate: table, row, amount, currency, date. The first entry converts every row that now has a rate.
- Selecting a row opens it on its form. There the accountant chooses a rate with `g+r`, including a manual one, and saves.

Check: "correct by hand" here means entering a manual rate, not typing the converted number, so every value keeps its proof. Tell me if you meant more.

## Known gaps

1. **Script totals skip waiting rows.** `SUM` leaves out NULL, and if every row is waiting a money total is 0 (`server/src/steel/snapshot.rs:313`, `508-525`). No warning is shown. Not changed.
2. **Filling a row does not re-run scripts.** Saves already run scripts before conversion, so a script reading the converted value sees the old one today too. A dependent value can stay out of date until the next save. Not changed.
3. **Rows that can never convert wait forever**, for example a currency the source doesn't publish. They show "Waiting for rate" and raise no error.
4. **Pricing `none` rounding** can give a long converted price. Found earlier; not fixed.
5. **FX journal 0.01 gap** stays parked, see `fx-journal-cent-gap.md`.
6. **"By" name: fixed.** The server returns the username as a display value on proof rows; the data menu shows "By filipko" (tested). Falls back to the id if the user is gone.
7. **Old configs lack new keys.** Your `~/.config/komp_ac_client/config.toml` was written before `choose_rate = ["g+r"]` (and the worktree's `price_actions`), so those keys do nothing for you. New configs have them. Add the lines by hand, or decide whether the client should fall back to default keys.
8. **Find picker selection: fixed.** After each query change the first match is highlighted (tested: "tuitest_quotes" after opening stock_results opens tuitest_quotes).
9. **Logging in twice exits the client** with "Authenticated session is unavailable" (`client/src/ui/handlers/ui.rs:392`). Existing behavior.
10. **No feedback** for `:save-rate` or unknown commands.
11. **Add Table** shows a raw `Some(SaveTableSuccess) dismissed.` status, and global tables appear twice under "All Profiles" in Admin. Existing behavior.
13. ~~Admin panel ignores navigation keys~~ fixed, see status table. Remaining: a focused button is shown only in bold (shared `render_button` style, used on every page), easy to miss. Changing it restyles all buttons, so left for you. Old note: (worktree, superadmin). Half fixed: it reloaded server data every frame (`src/ui/handlers/page_loaders.rs`), now once per selection change, so FPS went from 4 to ~900. Still open: `j`/`k`/Enter move nothing and no focus is visible, so a profile can't be selected and Add Table can't be reached. Seen in two runs. This blocked the end-to-end pricing test on a throwaway `tuitest_sales` table: the second setup save, entering a price and pricing a row have not been run on screen.
12. **Two rate formats.** The saved proof shows `25 CZK = 1 EUR`, the preview `1 EUR = 25 CZK`. Both are correct; they could match.

14. **No-match text: fixed.** Now "No match in published price lists (a draft list never supplies prices)", all four languages.
15. **Choice fields take typed text.** Typing into an option field (e.g. publication) mixes the filter with the old value (`publisheddraft`) until cleared. tui-canvas behavior.
16. **"Last saved" microseconds: fixed.** Shown to the second, tested on screen (`03-11-2026 10:14:26`).
19. **Picker filter in the worktree** still keeps the old highlight (typing "tuitest_sales" can open tuitest_sales_prices). Fixed in main; comes over with the merge.
17. **Picking a price saves in two steps:** Ctrl+S on the price screen applies the choice ("Price chosen. Save the row to keep it."), a second Ctrl+S saves the row. Correct, but a tester stopped after the first.
18. **Add Table is hard to drive** (choice lists close on Down, typed text lands in the wrong field). For the test, `tuitest_sales` was created through the server API instead.

## Not verified

- Financial reports and period closing: nothing found reading the converted column, but not traced in depth.
- Inventory valuation and required-money reads when the column is NULL: not traced. `stored_money::read_money` would fail on NULL if it ever reads this column.
- Accounting detection in `client/src/pages/forms/conversion_info.rs` (first generated money and date columns) has not been checked against a real accounting table.

## Work status (2026-11-03)

| Item | Status |
|---|---|
| Rate details in the data menu (main) | Fixed: the server never sent conversion definitions to the client. Tested on screen |
| Rate screen dates (main) | Fixed: dates are typed in your date order, sent as ISO. Tested on screen |
| Rate preview = saved value (main) | Fixed: preview rounded differently and targeted the accounting currency. Now it uses the column's target and rounding (new optional `target_currency` on the preview request). Tested: preview 4.11 = saved 4.11 |
| Manual rate label (main) | Fixed: it said "EUR per 1 CZK" but the server reads CZK per 1 EUR, so 0.04 would have meant 100 CZK ≈ 2500 EUR. Now "CZK per 1 EUR" |
| Manual correction (main) | Tested as filipko: manual 25, reason, confirm, save → 4.00 EUR, proof #2, method manual, reason shown |
| Link label after save (main) | Fixed: the save copied values back but not link labels, so the proof link kept showing the old proof id |
| Waiting row (main) | Tested as filipko: row dated 2026-11-04 saved, data menu shows original, target, basis date, "Waiting for rate", what happens next |
| `:healthcheck` (main) | Tested as filipko: lists the row with details, opens it, "Convert" reports 0 converted / 1 waiting (no rate yet). Converting with a real rate is covered by server tests only |
| Pricing picker and overview (worktree) | Tested: lists "Open sale_items" first with its policy |
| Pricing setup lists (worktree) | Tested: lists show; pricing's own tables are excluded; column lists are filtered by type |
| Leaving pricing screens (worktree) | Fixed: a page-layer guard let the focused list swallow Escape. Escape now leaves both setup and price screens (tested) |
| Price screen choices (worktree) | Fixed: choosing shows "Chosen: …", "Save to apply" and a required Reason field (tested) |
| Pricing setup save (worktree) | Fixed: setup dropped global tables from its catalog, so a link column it offered (e.g. `customer`) failed with "Pick the product column". Lists now offer only usable links; an unresolvable customer is an explicit error. Tested: Ctrl+S previews "Will create the table \"sale_items prices\", a source, the price list … Save again to create them." 26 pricing tests pass |
| Pricing end to end (worktree) | Tested on screen and in the DB: setup created `tuitest_sales_prices`, source, `tuitest list`, rule, link; price 12.50 entered; list published; sale row suggested 12.50 EUR, `g p` → Use suggested price → save stored 12.50, box shows Last saved |
| Price table name (worktree) | Fixed: setup named it `<table> prices` with a space, the server rejected it, so setup could never finish. Now `<table>_prices`, preview shows the same name |
| Admin panel (worktree) | Fixed: reloaded server data every frame (4 FPS), and Enter acted on a list cursor that did not follow focus. Tested: Enter, `j`, Enter selects `[*] rok_2017`; Add Table opens |
| New row after a priced row (worktree) | Fixed: going to a new empty row kept the previous row's "Last saved", choice and reason. Now cleared on reset (test added, 29 pricing tests pass). Tested on screen: new row shows no "Last saved", back on the saved row it returns |
| Pricing acceptance (worktree) | Tested end to end without saving data: picker, setup lists and preview, price box on sale_items (suggested price, list, min quantity, last saved), `g p` decision, Escape everywhere |

Tests run: client `conversion_info`/`rates`/save tests pass; server `conversion_test` 17 pass, `ecb::` 43 pass (incl. new rounding test).

## Test data to remove

- rok_2017 table `tuitest_quotes` (definition id 81), rows 1 and 2, and conversion proofs 1 and 2.
- rok_2017 tables `tuitest_sales` (id 82, 1 row) and `tuitest_sales_prices` (id 83, 1 row); pricing rows named `tuitest_sales` in `sources` (id 2), `price_rules` (id 2), `price_links` (id 2), and price list `tuitest list` (id 3).

## Process notes

- `rustfmt` on new files was denied earlier, so some new files were formatted by hand.
- `.codex` in main is an old empty read-only file. It makes `codex` fail when started from the worktree root, so runs start from the worktree's `client` folder. I left the file alone.
