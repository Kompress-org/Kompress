# komp_ac

TUI accounting system. Client/server application with two extracted open-source
libraries.

## Crates

| Crate | What | Published |
|-------|------|-----------|
| `client` | TUI application, uses `tui-pages` + `tui-canvas` | No - GPLv3 |
| `server` | Backend, gRPC services | No - AGPLv3 |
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

## Server database builds

| Build | PostgreSQL | Intended use |
|---|---|---|
| `cargo build --release --package server` | Upstream embedded | Development and compatible Linux targets |
| `nix build '.?submodules=1#portable-server'` | Musl embedded | Portable x86-64 Linux deployment |
| `cargo build --release --package server --no-default-features` | External | Separately managed PostgreSQL |

All builds contain and apply the SQLx migrations. See
[`server/README.md`](server/README.md) for configuration.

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
in the desktop sidebar. The shop remains available independently of komp_ac.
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

Use **Receive changes** for shop orders, stock changes and operational status.
Reception also runs once per minute while the Eshop page is open. Edit products,
variants, prices, visibility and checkout options in the normal ERP record grid,
then use the resource's **Publish changes** button. Publish referenced categories
and products before their children. Publication receives outstanding shop changes
first. Opening the page or receiving changes does not publish ERP drafts.

The page includes image upload and order payment, shipment, delivery and cancellation
actions. Copy the uploaded filename into the bound image field, then publish its
record. Carrier dispatch uses the shop's existing shipment worker and configuration.
Payment method availability, currencies and bank details are editable; payment and
carrier credentials remain shop deployment settings. Orders and customer accounts
are received from the shop; passwords and login/recovery secrets are never exchanged.

The shop admin remains editable. Its changes take effect immediately in the shop,
including while komp_ac is stopped, and are received into the bound ERP records
on the next synchronization. This is a second editing interface for the same
managed data. ERP validation still applies and competing edits require review.

Incoming writes use the existing ERP row validation, scripts, aliases, revisions
and idempotency. Bind writable fields when receiving into existing tables; computed
or ledger-owned fields remain subject to their existing rules. A rejected import
stays visible for correction. This module does not create a second inventory ledger
or automatically post accounting documents from orders.

Interrupted publications keep their original request ID and payload for retry.
Independent field edits merge; competing edits require **Use ERP** or **Use shop**.
Concurrent changes to absolute stock quantities require review, including equal
quantities: snapshots cannot distinguish two sales from two inventory counts.
Keeping ERP values leaves them pending publication. A shop deletion never deletes
an ERP business record: accept the removal to retain it locally, or keep ERP and
publish to recreate the listing. Prefer the product's published flag for withdrawal.

Disable the module to pause exchanges while preserving its data and bindings.
Re-enable it to resume. A profile cannot be redirected to a different shop database;
reconciliation is required for such a migration. No automated journal pruning is
included; retain shop and ERP exchange tables with their respective database backups.

Focused verification (not run to completion during implementation):

```sh
cargo test --offline -p server --features custom_eshop --lib modules::eshop
cargo test --offline -p server --features custom_eshop --lib capabilities::storage_contract_tests::eshop
```

Use the configured development database and existing build feature set. Also
exercise the desktop connection, starter tables, renamed field bindings, image
upload and publication against the shop; stop komp_ac, place an order, restart,
receive it, and retry an interrupted publication. Shop request tests are documented
in the eshop repository. Verify that ordinary users cannot change connection
settings or publish tables without the corresponding ERP permissions.
