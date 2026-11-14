#!/bin/sh

set -eu

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
    printf 'Usage: %s INPUT.csv [OUTPUT.csv]\n' "$0" >&2
    exit 2
fi

python3 - "$@" <<'PY'
import csv
import sys
from collections import defaultdict


def main():
    with open(sys.argv[1], encoding="utf-8-sig", newline="") as source:
        reader = csv.reader(source, strict=True)
        header = next(reader, [])
        if header.count("Firma") != 1:
            raise ValueError('Expected exactly one "Firma" column in the header')

        firma_column = header.index("Firma")
        occurrences = defaultdict(list)
        next_line = reader.line_num + 1
        for row in reader:
            line_number = next_line
            next_line = reader.line_num + 1
            if not row:
                continue
            if len(row) != len(header):
                raise ValueError(f"Unexpected column count at CSV line {reader.line_num}")
            occurrences[row[firma_column]].append(line_number)

    def write_report(output):
        writer = csv.writer(output, quoting=csv.QUOTE_ALL, lineterminator="\n")
        writer.writerow(["Firma", "count", "lines"])
        for firma, lines in occurrences.items():
            if len(lines) > 1:
                writer.writerow([firma, len(lines), ", ".join(map(str, lines))])

    if len(sys.argv) == 2 or sys.argv[2] == "-":
        write_report(sys.stdout)
    else:
        with open(sys.argv[2], "w", encoding="utf-8", newline="") as output:
            write_report(output)


try:
    main()
except (OSError, UnicodeError, csv.Error, ValueError) as error:
    print(f"Error: {error}", file=sys.stderr)
    sys.exit(1)
PY
