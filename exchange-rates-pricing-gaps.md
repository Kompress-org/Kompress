# Exchange rates and pricing

The server does not fill waiting rows automatically. Every conversion proof records the person who accepted it. A waiting row is converted by re-saving it or choosing its rate; period close blocks rows that are still waiting.

Each converted amount stores a rate mode: `none`, `date`, `rate`, or `date_and_rate`. A chosen custom rate is an exact saved `custom_rates` row, pinned by its record id and version. Once written, a conversion and its proof are immutable; corrections use a storno, new row, or correcting journal entry.

`:healthcheck` lists waiting rows with their table, row, amount, currency, and date. Opening a row lets the accountant set its rate mode, publication date, and saved custom-rate link before saving.

## Open gaps

1. Script totals skip waiting rows because `SUM` ignores NULL.
2. Saving a rate does not re-run scripts that already read the converted value during that save.
3. A row whose currency can never be published by its source waits forever.
