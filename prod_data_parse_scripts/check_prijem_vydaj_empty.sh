#!/bin/sh

set -eu

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
    printf 'Usage: %s INPUT.csv [OUTPUT.csv]\n' "$0" >&2
    printf 'Without OUTPUT.csv, report empty rows. With OUTPUT.csv, write the CSV with those rows removed.\n' >&2
    exit 2
fi

python3 - "$@" <<'PY'
import csv
import sys
from pathlib import Path


def main():
    remove_empty = len(sys.argv) == 3
    if remove_empty and sys.argv[2] != "-":
        output_path = Path(sys.argv[2])
        if output_path.exists() and output_path.samefile(sys.argv[1]):
            raise ValueError("The output must be different from the input CSV")

    empty_fields = ("Pocet MJ", "Karta", "SklTovar", "Sarza", "Cena pri")
    with open(sys.argv[1], encoding="utf-8-sig", newline="") as source:
        reader = csv.reader(source, strict=True)
        header = next(reader, [])
        columns = {}
        for name in (*empty_fields, "Datum", "V/P cis."):
            if header.count(name) != 1:
                raise ValueError(f'Expected exactly one "{name}" column in the header')
            columns[name] = header.index(name)

        matches = []
        kept_rows = []
        for row_number, row in enumerate(reader, start=2):
            if not row:
                if remove_empty:
                    kept_rows.append(row)
                continue
            if len(row) != len(header):
                raise ValueError(f"Unexpected column count at CSV row {row_number}")
            if all(not row[columns[name]].strip() for name in empty_fields):
                matches.append([row_number, row[columns["Datum"]], row[columns["V/P cis."]]])
            elif remove_empty:
                kept_rows.append(row)

    def write_report(output):
        writer = csv.writer(output, quoting=csv.QUOTE_ALL, lineterminator="\n")
        writer.writerow(["row", "Datum", "V/P cis."])
        writer.writerows(matches)

    def write_filtered(output):
        writer = csv.writer(output, quoting=csv.QUOTE_ALL, lineterminator="\n")
        writer.writerow(header)
        writer.writerows(kept_rows)

    if not remove_empty:
        write_report(sys.stdout)
    else:
        if sys.argv[2] == "-":
            write_filtered(sys.stdout)
        else:
            with open(sys.argv[2], "w", encoding="utf-8", newline="") as output:
                write_filtered(output)
        print(f"Removed {len(matches)} empty rows.", file=sys.stderr)


try:
    main()
except (OSError, UnicodeError, csv.Error, ValueError) as error:
    print(f"Error: {error}", file=sys.stderr)
    sys.exit(1)
PY
