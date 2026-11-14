# Personal verification notes

- `Sk_Osnova`: verified as correct by the user.
- `Uc_Osnova`: verified as correct by the user.
- `Uctovnictvo`: done; column order still needs review.
- `adresar`: verified as valid by the user.
- `Skladova_karta`: user notes that `Tovar` should be part of `Sk_Osnova`.
- `Tovar`: the `Tovar` field needs a check. It is plain text for now (no longer copied from `Skladova_karta` through `C.Karty`), because the legacy `Sk_Osnova` data is not compatible. Make it compatible in the future.
