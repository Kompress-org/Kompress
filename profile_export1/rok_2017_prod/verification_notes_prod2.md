# Personal verification notes

- `Sk_Osnova`: verified as correct by the user.
- `Uc_Osnova`: verified as correct by the user.
- `Uctovnictvo`: done; column order still needs review.
- `adresar`: verified as valid by the user.
- `Skladova_karta`: user notes that `Tovar` should be part of `Sk_Osnova`.
- `Tovar`: the `Tovar` field needs a check. It is plain text for now (no longer copied from `Skladova_karta` through `C.Karty`), because the legacy `Sk_Osnova` data is not compatible. Make it compatible in the future.
- `Tovar.DPH %`: the projection from `Skladova_karta.DPH %` through `C.Karty` was temporarily removed from `rok_2017_prod3.kompress-profile.json` for import consistency. The field is currently an independently editable decimal (`numeric`). Restore the projection once import consistency is resolved.
- `Tovar.Sarza`: the projection from `Skladova_karta.Sarza` through `C.Karty` was temporarily removed from `rok_2017_prod3.kompress-profile.json` for import consistency. The field is currently independently editable text. Restore the projection once import consistency is resolved.
- `Prijem_Vydaj.Pohyb`: the script that automatically added to or subtracted from `Skladova_karta.Na sklade` through `Karta`, based on the sign of `Pocet_MJ`, was not ported from `rok_2017_prod2.kompress-profile.json`. This stock movement logic needs a fix before it is implemented. The `Spolu` calculation (quantity × price) remains. This script is still valid in `rok_2017_prod2.kompress-profile.json` but I think it should not be done via scripts but rather embeded feature to push to quantity ledger. We also removed Pohyb column used for this script
