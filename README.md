# kompress

TUI accounting system. Client/server application with two extracted open-source
libraries.

## Crates

| Crate | What | Published |
|-------|------|-----------|
| `client` | TUI application, uses `tui-pages` + `tui-canvas` | No - GPLv3 |
| `server` | Backend, gRPC services | No - AGPLv3 |
| [`kompress-peppol-check`](peppol-validator/) | Optional offline Peppol validator with its own Cargo workspace | No - MPL-2.0 |
| `common` | Shared protobuf types | No - GPLv3 |
| `search` | Full-text search (Tantivy) | No - AGPLv3 |
| [`tui-pages`](https://crates.io/crates/tui-pages) | Multi-page TUI navigation framework | Yes — MIT, [docs](https://tui-pages.farmeris.sk) |
| [`tui-canvas`](https://crates.io/crates/tui-canvas) | Form / textarea / text input TUI widgets | Yes — MIT |
| `tui-canvas-validation-core` | Validation primitives for `tui-canvas` | Yes — MIT |

## Development

Server and client:

```
cargo watch-server
cargo watch-client
```

These aliases only watch each application's local dependency tree. They build
through Cargo, then run the binary separately so concurrent tests can reuse the
same build cache.

To connect a client to a second server instance, override its gRPC endpoint:

```
GRPC_ENDPOINT='http://[::1]:50052' cargo watch-client
```

## Pull requests across repositories

Use the same branch name in Kompress and each affected submodule. Open every
PR against `main`. Push the submodule commits first, then commit their updated
pointers on the Kompress branch and push it before opening the submodule PRs.
The root PR tests exactly those pinned commits. Update the pointers whenever
the related code changes.

Server and GUI PRs from the same repository use the matching Kompress branch
and overlay their own PR commit. GUI tests and both release builds share one
Kompress commit. If the branch is absent, CI uses Kompress `main` unless the
PR description contains `[requires-kompress]`, which makes a missing branch
an error. Rerun the submodule jobs if only the Kompress branch changed.

## Server database builds

| Build | PostgreSQL | Intended use |
|---|---|---|
| `cargo build --release --package server` | Upstream embedded | Development and compatible Linux targets |
| `nix build '.?submodules=1#portable-server'` | Musl embedded | Portable x86-64 Linux deployment |
| `cargo build --release --package server --no-default-features` | External | Separately managed PostgreSQL |

All builds contain and apply the SQLx migrations. See
[`server/README.md`](server/README.md) for configuration.

Review an eFaktúra in **Outgoing invoices**. Choose a text or Typst template
attached to the invoice table to preview its PDF. You can edit the issue date
until you confirm issuance. The server freezes the reviewed data and saves
the available originals in Legal Archive. Confirm any missing files explicitly.
A missing PDF can be generated later from the frozen invoice.
Generating a PDF in Documents leaves the invoice open. Deliver it separately,
then use **Mark as sent** to record who marked it and when.
This declaration provides no delivery evidence.

To check Billing locally, install the optional [standalone validator](peppol-validator/README.md)
and [register it on the server](server/docs/peppol_validation.md).
Local validation errors require a separate confirmation to proceed.
In **Admin → Invoice validation**, administrators can test each program with
sample invoices, choose a primary and backups, or turn off local checks for
all profiles in the database. Save the default selection to keep newly
registered helpers inactive until explicitly selected.

The [server](server/src/modules/einvoicing/local_validation/) and
[desktop](client-gui2/src/modules/einvoicing/local_validation/) integrations
each live in the invoicing module's `local_validation` directory.

Client with tracing:

```
cargo watch -x 'run --package client --features ui-debug -- client'
```

## License

Application code (server, search): AGPL-3.0-or-later.
Application code (client, common): GPL-3.0-or-later.

Libraries (tui-canvas, tui-pages, tui-canvas-validation-core): MIT.


## Eshop module

This integration is included only when the server and desktop are compiled with
the `custom_eshop` feature.

Enable `eshop` in the selected profile's module settings, then open **Eshop**
in the desktop sidebar. The shop remains available independently of kompress.
Set `ERP_API_TOKEN` on the shop to a random secret of at least 32 characters,
restart it, and connect its HTTPS origin and token in this page. Local development
also accepts HTTP on localhost. The server stores the credential; workspace
responses and exposed module tables do not return it.

Bind shop resources to ordinary ERP tables and fields, or choose **Create starter
tables**. Bindings use column IDs and survive renaming aliases. Prices support
EUR money columns with exact cent conversion, references support links to other
bound tables, and timestamps require `instant(6)`. Starter tables use these
conversions. Category parent IDs remain shop IDs because managed tables do not
support self-links. New ERP drafts may leave shop-generated IDs and timestamps
empty.

For existing ERP records that correspond to shop records, map the shop `id` field
to a bigint column and populate their existing shop IDs before the first receive.
A unique match attaches that ERP record and preserves its editable values; duplicate
IDs require review. Records without a match are imported as new rows. Composite
relationship resources are imported separately; no matching by product name or SKU
is assumed. Bind related resources before receiving fields that use record links.
Unbound resources remain queued until bound.

**How changes move.** Saving a row bound to the shop marks it for sending in
the same transaction; the save never waits for the shop. A background sender on
the server is notified when the save commits and sends the row, guarded by the
shop record's version. Imports, scripts and the record form are all covered,
because the mark is made where every row write passes.

- **Sent:** the shop's new version becomes the common ground for later edits.
- **The shop changed the record meanwhile** (409): the shop's state is merged
  into the ERP row. Edits of different fields combine and are sent again. A
  field changed on both sides waits in **Changes to review**, which shows the
  ERP and shop values side by side to choose per field (or **Keep ERP values** /
  **Accept shop values** for the whole record); the shop's other changes are
  applied at once.
- **The shop refused it:** the row is listed with the shop's reason and is sent
  again after its next edit.
- **The shop is unreachable:** the row stays marked. The sender retries after
  1, 5 and 30 minutes, then waits for the next save or **Synchronize**.

Each outcome is shown as a notice in the desktop app, updated in place. Nothing
else runs on a timer.

**Receiving.** **Synchronize** receives the shop's changes (orders, website
edits, stock movements) and wakes the sender. Opening a bound table in the record
view receives first, so editing starts from current data. A shop record kompress
already has at that version is skipped, including the echo of its own writes.
**Send unsent records** queues every row of a resource the shop has never had
(rows that existed before binding, or that were refused). Publish categories and
products before their children; the sender orders a batch parents-first.

**Stock** travels as movements, never as a value. Shop movements (sales, admin
corrections, imports) are an ordinary resource: bind `stock_movements` to an ERP
table of movements, and they arrive as rows of it. Rows added to that table in
kompress (e.g. a goods receipt) are sent to the shop as new movements; a movement
is never changed afterwards, so correct one with another row. The ERP's stock is
a quantity-ledger column on the variants table, fed by a script on the movements
table, as with any other ledger in kompress. Bind the variant `stock` field to a
plain column to see the shop's balance beside it. Starter tables set all of this
up: `shop_stock_movements`, its script, and the `stock` ledger on
`shop_product_variants`.

The exchange writes rows on the server, where no one computes script columns
for it as the desktop app does. Its writes therefore let the server store what a
table's scripts compute for any value it leaves out; values it does send are
still checked (`ComputedValues::Server` in `tables_data`).

The page includes image upload and order payment, shipment, delivery and cancellation
actions. Copy the uploaded filename into the bound image field and save its
record. Carrier dispatch uses the shop's existing shipment worker and configuration.
Payment method availability, currencies and bank details are editable; payment and
carrier credentials remain shop deployment settings. Orders and customer accounts
are received from the shop and are read-only here; passwords and login/recovery
secrets are never exchanged.

Incoming writes use the existing ERP row validation, scripts, aliases, revisions
and idempotency. A shop value replacing a row that other records link to is
confirmed automatically, as the record form would ask. A shop deletion of a
business record (product, category, …) never deletes the ERP record: it waits for
review. Relationship records the shop marks as links (tags on products, discount
memberships and assignments, collision choices, product images) are removed in
the ERP too, unless the ERP row was edited since the last exchange. Negotiated
prices are agreements, not links: their deletion waits for review. Deleting an ERP row deletes
the shop record where the shop allows it. Prefer the product's published flag for
withdrawal.

Disable the module to pause exchanges while preserving its data and bindings.
Re-enable it to resume. A profile cannot be redirected to a different shop database;
reconciliation is required for such a migration. No automated journal pruning is
included; retain shop and ERP exchange tables with their respective database backups.

Tests:

```sh
cargo test -p server --features custom_eshop --lib modules::eshop
cargo test -p server --features custom_eshop --lib capabilities::storage_contract_tests::eshop
```

`modules::eshop::e2e_tests` runs the whole exchange against a running shop
(receive, send, merge after 409, review of competing edits, stock movements both
ways, the starter tables, the background sender, retries while the shop is
down). It is ignored by default; its module documentation shows how to start the
shop and run it.

The shop's feed returns a change once every older write transaction on its
Postgres server has finished. Long write transactions in other databases on the
same server delay reception (nothing is lost; it arrives on a later receive).
