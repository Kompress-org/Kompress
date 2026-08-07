# Komp účtovníctvo

Príkazy na vytvorenie základných účtovných evidencií pre Komp.

## Adresár

Vytvorenie firmy alebo kontaktu v adresári:

```text
adresar vytvor \
  --firma <firma> \
  --ulica <ulica> \
  --psc <psc> \
  --mesto <mesto> \
  --stat <stat> \
  --banka <banka> \
  --ucet <ucet> \
  --ico <ico> \
  --kontakt <kontakt> \
  --telefon <telefon>
```

Polia:

| Pole | Význam |
| --- | --- |
| `firma` | Názov firmy alebo subjektu |
| `ulica` | Ulica a číslo |
| `psc` | PSČ |
| `mesto` | Mesto |
| `stat` | Štát |
| `banka` | Názov banky |
| `ucet` | Číslo bankového účtu |
| `ico` | IČO |
| `kontakt` | Kontaktná osoba alebo e-mail |
| `telefon` | Telefónne číslo |

## Skladová karta

Vytvorenie skladovej karty:

```text
skladova-karta vytvor \
  --datum <datum> \
  --cislo-skladu <cislo_skladu> \
  --cislo-karty <cislo_karty> \
  --tovar <tovar> \
  --dph <dph_percent> \
  --sarza <sarza> \
  --balenie <balenie> \
  --hodnota <hodnota> \
  --dodavatel <ico-alebo-id-z-adresara>
```

Polia:

| Pole | Význam |
| --- | --- |
| `datum` | Dátum vytvorenia alebo zaradenia karty |
| `cislo-skladu` | Číslo skladu |
| `cislo-karty` | Číslo skladovej karty |
| `tovar` | Názov alebo identifikácia tovaru |
| `dph` | Sadzba DPH v percentách |
| `sarza` | Číslo alebo označenie šarže |
| `balenie` | Typ alebo množstvo balenia |
| `hodnota` | Hodnota tovaru |
| `dodavatel` | Dodávateľ vybraný záznamom v `adresar` |

Hodnota `dodavatel` musí odkazovať na existujúci záznam v adresári, napríklad
pomocou IČO alebo interného ID adresára. Dodávateľa nie je potrebné zadávať
ako voľný text.
