#!/bin/sh

set -eu

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
    printf 'Usage: %s INPUT.csv [OUTPUT.csv]\n' "$0" >&2
    printf 'Without OUTPUT.csv, report mismatches. With OUTPUT.csv, write corrected rows.\n' >&2
    exit 2
fi

python3 - "$@" <<'PY'
import csv
import sys
from decimal import Decimal, DecimalException, ROUND_HALF_UP, localcontext
from pathlib import Path
from tempfile import NamedTemporaryFile


def read_decimal(raw, column, row_number):
    try:
        value = Decimal(raw.strip())
    except DecimalException:
        raise ValueError(f"CSV row {row_number}, column {column}: {raw!r} is not a valid decimal")
    if not value.is_finite():
        raise ValueError(f"CSV row {row_number}, column {column}: {raw!r} is not a finite decimal")
    return value


def main():
    correct = len(sys.argv) == 3
    with open(sys.argv[1], encoding="utf-8-sig", newline="") as source:
        reader = csv.reader(source, strict=True)
        header = next(reader, [])
        columns = {}
        for name in ("PocetMJ", "JPC", "PC"):
            if header.count(name) != 1:
                raise ValueError(f'Expected exactly one "{name}" column in the header')
            columns[name] = header.index(name)

        mismatches = []
        corrected_rows = []
        for row_number, row in enumerate(reader, start=2):
            if not row:
                if correct:
                    corrected_rows.append(row)
                continue
            if len(row) != len(header):
                raise ValueError(f"Unexpected column count at CSV row {row_number}")

            quantity, unit_price, actual = (
                read_decimal(row[columns[name]], name, row_number)
                for name in ("PocetMJ", "JPC", "PC")
            )
            with localcontext() as context:
                context.prec = max(28, sum(
                    len(value.as_tuple().digits) + abs(value.as_tuple().exponent)
                    for value in (quantity, unit_price, actual)
                ) + 4)
                expected = (quantity * unit_price).quantize(Decimal("0.01"), rounding=ROUND_HALF_UP)
                if actual != expected:
                    mismatches.append([
                        row_number,
                        row[columns["PocetMJ"]],
                        row[columns["JPC"]],
                        row[columns["PC"]],
                        format(expected, "f"),
                        format(actual - expected, "f"),
                    ])
                if correct:
                    row[columns["PC"]] = format(expected, "f")
                    corrected_rows.append(row)

    def write_report(output):
        writer = csv.writer(output, quoting=csv.QUOTE_ALL, lineterminator="\n")
        writer.writerow(["row", "PocetMJ", "JPC", "PC", "expected_PC", "difference"])
        writer.writerows(mismatches)

    def write_corrected(output):
        writer = csv.writer(output, quoting=csv.QUOTE_ALL, lineterminator="\n")
        writer.writerow(header)
        writer.writerows(corrected_rows)

    if not correct:
        write_report(sys.stdout)
    else:
        if sys.argv[2] == "-":
            write_corrected(sys.stdout)
        else:
            destination = Path(sys.argv[2])
            temporary_path = None
            try:
                with NamedTemporaryFile(
                    mode="w", encoding="utf-8", newline="", dir=destination.parent,
                    prefix=f".{destination.name}.", suffix=".tmp", delete=False,
                ) as output:
                    temporary_path = Path(output.name)
                    write_corrected(output)
                temporary_path.replace(destination)
            finally:
                if temporary_path is not None:
                    temporary_path.unlink(missing_ok=True)
        if mismatches:
            write_report(sys.stderr)
        print(f"Corrected {len(mismatches)} mismatched PC values.", file=sys.stderr)


try:
    main()
except (OSError, UnicodeError, csv.Error, ValueError, DecimalException) as error:
    print(f"Error: {error}", file=sys.stderr)
    sys.exit(1)
PY
