# Personal verification notes

Based on `rok_2017_prod2.kompress-profile.json` and `verification_notes_prod2.md`.

Included tables, with definitions unchanged:

- `Sk_Osnova`: verified as correct by the user.
- `Skladova_karta`: explicitly approved for inclusion by the user; the source note that `Tovar` should be part of `Sk_Osnova` remains unresolved.
- `Uc_Osnova`: verified as correct by the user.
- `Uctovnictvo`: explicitly approved for inclusion by the user; column order still needs review.
- `adresar`: verified as valid by the user; retained as the original global table reference.

All other custom tables are excluded because they have no explicit approval in the source notes.

Modules and module table configuration are unchanged. Invoice template registrations, pricing sources, price lists, pricing bindings, and sales rules referring to excluded tables are removed. The original invoice template and preview files are retained as assets.
