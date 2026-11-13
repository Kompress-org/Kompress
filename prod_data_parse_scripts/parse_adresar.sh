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

        countries[""] = "SK"
        countries["SLOVENSKO"] = "SK"
        countries["S;OVENSKO"] = "SK"
        countries["SLOVENSK0"] = "SK"
        countries["SLOVEMSKO"] = "SK"
        countries["SLOVESNKO"] = "SK"
        countries["SLOVENKO"] = "SK"
        countries["CESKA REP."] = "CZ"
        countries["CESKO"] = "CZ"
        countries["CEKSA REP."] = "CZ"
        countries["CEKA REP."] = "CZ"
        countries["CESKA REP"] = "CZ"
        countries["AUSTRIA"] = "AT"
        countries["BULHARSKO"] = "BG"
        countries["BULGARIA"] = "BG"
        countries["FRANCUZKO"] = "FR"
        countries["FRANCE"] = "FR"
        countries["RUSSIA"] = "RU"
        countries["RUSKO"] = "RU"
        countries["CHINA"] = "CN"
        countries["HUNGARY"] = "HU"
        countries["MADARSKO"] = "HU"
        countries["NEMECKO"] = "DE"
        countries["INDIA"] = "IN"
        countries["SPANIELSKO"] = "ES"
        countries["MOLDAVSKO"] = "MD"
        countries["POLSKO"] = "PL"
        countries["SWEDEN"] = "SE"
        countries["HOLANDSKO"] = "NL"
        countries["CHORVATSKO"] = "HR"
        countries["BELGIUM"] = "BE"
        countries["ITALY"] = "IT"
    }

    {
        sub(/\r$/, "", $0)
    }

    NR == 1 {
        print
        next
    }

    {
        if (!($12 in countries)) {
            printf "Unknown Stat on line %d: %s\n", NR, $12 > "/dev/stderr"
            exit 1
        }

        $12 = countries[$12]
        print
    }
' "$input"
}

if [ "$output" = "-" ]; then
    process_csv
else
    process_csv > "$output"
fi
