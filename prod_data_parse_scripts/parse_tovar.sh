#!/bin/sh

set -eu

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
    printf 'Usage: %s INPUT.csv [OUTPUT.csv]\n' "$0" >&2
    exit 2
fi

input=$1
output=${2:--}

process_csv() {
    awk -F '\",\"' '
    BEGIN {
        OFS = FS
    }

    {
        sub(/\r$/, "", $0)
    }

    NR == 1 {
        $14 = "PC"
    }

    NR > 1 {
        if ($8 == "") {
            next
        }

        if ($6 == "-  -") {
            $6 = ""
        }

        price = "0.00"
        price_count = 0
        for (i = 14; i <= 16; i++) {
            if ($i != "0.00") {
                price = $i
                price_count++
            }
        }

        if (price_count > 1) {
            printf "CSV row %d: multiple nonzero PC values\n", NR > "/dev/stderr"
            exit 1
        }

        $14 = price
    }

    {
        for (i = 17; i <= NF; i++) {
            $(i - 2) = $i
        }
        NF -= 2
        print
    }
' "$input"
}

if [ "$output" = "-" ]; then
    process_csv
else
    process_csv > "$output"
fi
