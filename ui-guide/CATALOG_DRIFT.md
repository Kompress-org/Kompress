# UI guide: stopping catalog drift

Status: idea only, nothing built. Written 2026-11-01 so we can come back to it.

## The problem

The guide's knowledge of the UI is hand-written in `ui-guide/src/catalog/data/`. When
`client`, `client-gui2` or `server` change, the catalog goes out of date without any
warning, and the MCP tells the LLM things that are no longer true.

Example: the TUI predkontácie page and its intro button (worktree
`komp_ac-tui-accounting`) are not in the catalog.

| File | Lines | Holds |
|---|---:|---|
| `destinations.rs` | 796 | Pages, labels, requirements |
| `edges.rs` | 179 | Links between pages |
| `workflows.rs` | 729 | Step-by-step flows |
| `help.rs` | 97 | Help text |

## How hard is it to stop hardcoding, without a redesign?

| Part | Without hardcoding | Difficulty |
|---|---|---|
| Keys | Already resolved from config at runtime | Done |
| Labels | Read from the locale files by key | Easy |
| Page list | Each page declares its label and requirement; the GUI route table is exported at build time | Medium: touches every page in both clients |
| Links between pages | Navigation is scattered through handlers, such as `AppAction::Navigate` in the intro page, so it must become declared data first | Hard: refactor of both clients |
| Workflows and help | Not derivable: code doesn't say which steps achieve a goal, or in what order | Not possible |

These ratings come from a quick look at the code, not a full audit.

## Option A: keep it hardcoded and add checks

The smaller option:

1. Edit the catalog by hand when features change.
2. Remove the copied labels and read them from the locale files.
3. Add a test that fails when a page or GUI route has no catalog entry.

More checks can be added if needed:

| Change | What catches it |
|---|---|
| New or renamed TUI page | Exhaustive match from `Page` to `DestinationId`, with no wildcard |
| New or renamed GUI route | Test comparing the routes in `App.tsx` with the catalog |
| Label changed or removed | Test that every `label_key` exists in the locale files |
| Key or action removed | Test that every workflow action exists in the client's action registry |
| Server permission or module changed | Server test that every catalog requirement and module exists in its registry |

The tests belong in `client` and `server`, because `ui-guide` deliberately doesn't
depend on them. The `router.rs:23`-style comments in the catalog should go, since they
go stale.

Limit: a workflow can reference only valid pages and actions, yet no longer describe
how the feature works.

## Option B: clients run from one shared map (recommended)

Stop describing the clients in a catalog and have them run from that description. A
single map in `common` defines every page and link. The router, buttons, menus and the
MCP all read from it. This is allowed to redesign the clients.

```rust
PageDef {
    id: PageId::PostingTemplates,
    label_key: "intro-btn-posting-templates",
    requirement: Requirement::Authenticated,
    clients: &[Tui],
    links: &[PageId::PostingTemplate],
}
```

It is still written by hand once, but it is the only copy. If a button isn't in the
map, it doesn't exist in the app. Adding a page to the map is how you add the page.

| Part | How it stops drifting |
|---|---|
| TUI pages | `PageId` maps to `Page` with an exhaustive match, so a missing page won't compile |
| GUI pages | TS types are generated from `PageId`, and `App.tsx` builds its routes from them, so a missing page fails the TS compile |
| Links | Buttons and menus are rendered from `links`, so the route search uses what users actually see |
| Current page | The MCP asks the running client what is on screen, using only labels and actions, never row data; the TUI's `page_spec` already holds part of this |
| Workflows | Steps become typed (`Open(PageId)`, `Do(Action)`), so a rename or removal breaks the compile |
| Workflow meaning | The most important workflows also run as e2e tests, so "these steps no longer work" fails a test |

### Suggested order

1. TUI map, built on the existing `Page` and `page_spec`.
2. The MCP's live "what's on screen" view.
3. Move the GUI onto the generated types and routes.
4. Convert workflows to typed steps.
5. Add e2e tests only for the flows accountants use most.

### Cost and limits

- Big redesign: it touches navigation in both clients. It can go in the stages above.
- Form and Record pages depend on the table, so the map declares the page type and the
  table is filled in at runtime. The server already does this for the guide.
- Commands and go-to-definition links must also go through the map, or they become a
  new way to drift. This has not been checked against all the navigation code, so
  expect surprises here.
- Workflows stay hand-written. Only those with e2e tests are checked for meaning, and
  the tests show the steps still run, not that the explaining text is still good.

### Rules that still apply

- The MCP sends no row data.
- Keys keep coming from config and are never written into the map.
- The server remains the authority on permissions; `requirement` only decides what is
  shown.
