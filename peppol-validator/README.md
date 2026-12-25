# Optional local Peppol validator

`kompress-peppol-check` runs offline, once per UBL 2.1 invoice or credit note.
It checks the schema with libxml2 and runs the EN 16931 and Peppol Schematrons
with SaxonC-HE. The Rust executable owns a small C ABI adapter to Saxonica's
in-memory C++ API. Only the executable links those libraries. Its Cargo workspace
and lockfile are independent of Kompress. The server runs without this package.

For outgoing Peppol documents, **Check** can lock a draft only after this
helper or another configured validator returns a valid, current report
without errors. Warnings are allowed. Errors or a missing report leave the
draft open. **Send** still requires the digital postman’s approval.
Opening a received document requires no local report. Local findings cannot confirm
delivery, tax reporting or compliance with rules outside the selected release.

## Install on a Linux server

The example uses Linux x86_64 with glibc. Install Rust with Cargo, C and C++17
compilers, pkg-config, libxml2 development files (2.14 or newer), zlib development
files and the linker required by the checkout. The download script needs curl,
jq and sha256sum. The helper does not require Python or a JVM.

1. Unpack the [SaxonC-HE 13.1.1 native SDK](https://www.saxonica.com/html/download/c.html)
   into a trusted permanent directory on the host. The path in `SAXONC_HOME`
   must contain `SaxonCHE`, `SaxonCCoreHE` and `src`. The build compiles the SDK's
   wrapper sources and embeds the library search path to the native HE core.
   Ensure the server account cannot modify the installation or its parent directories.
2. From this directory, prepare the rules, test and install the executable.
   The final command needs write access to the install destination.

```sh
export SAXONC_HOME=/opt/saxonica/SaxonCHE-linux-x86_64-13-1-1
export KOMPRESS_PEPPOL_RULES="$PWD/target/rules"
./fetch-rules.sh "$KOMPRESS_PEPPOL_RULES"
cargo test --locked --bin kompress-peppol-check --test validator -- --test-threads=1
cargo build --release --locked
install -m 755 target/release/kompress-peppol-check /usr/local/bin/
```

3. Set `KOMPRESS_PEPPOL_VALIDATORS=/usr/local/bin/kompress-peppol-check` in the
   Kompress server's environment and restart the server. On Linux, separate
   additional absolute paths with a colon. Only register trusted programs
   under administrator control. Selected helpers receive full invoice data.
   The environment order applies until an administrator first saves settings.
4. Open **Admin → Invoice validation** in the desktop app. Test one helper or
   choose **Test all**. Finding the executable alone does not confirm it works.
   The server checks that each tested helper accepts a valid sample and flags
   a second sample missing its buyer reference. The supplied helper runs both
   tests offline without using customer data or contacting the postman.
5. Choose the primary helper and any backups in priority order. Select **Save**
   even if the defaults already match your choice. This fixes the selection
   and order for all profiles in the database. Newly registered helpers stay
   unselected until you add them here. Turning off local checks prevents
   **Check** from locking outgoing Peppol drafts. Changes to the trusted
   paths still require a server restart.

The nine rule assets can also be provisioned on a connected build host from
[the manifest](peppol-rules.json). Point `KOMPRESS_PEPPOL_RULES`
to the directory containing the nine named files. The build rechecks every
SHA-256 digest and embeds the verified rules. There are no runtime rule
downloads, external schema lookups or per-document files. Install the matching
native libraries at the same paths when moving the executable to another host.

## Process contract

Run `kompress-peppol-check 3.1.0 < tests/invoice.xml` with the supplied synthetic
sample. The server selects the release, either `3.0.22` or `3.1.0`, and writes
one UTF-8 document to stdin. The helper selects Billing or
[Self-Billing](https://docs.peppol.eu/poacc/self-billing/3.0/2026-Q4/release-notes/)
from the UBL `CustomizationID`. The server's release identifier selects the
matching pair of releases. Billing 3.0.22 pairs with Self-Billing 3.0.2
and Billing 3.1.0 pairs with Self-Billing 3.1.0. Re-run the download script
when upgrading an existing installation. A successful process returns one
JSON report on stdout using the server's release identifier.

```json
{"version":"3.1.0","issues":[]}
```

Every finding has `layer` (`xsd`, `en16931` or `peppol`), `severity` (`error` or
`warning`), `rule_id`, `location` and `message`. Schema failures stop processing
before the Schematrons. A report containing errors also exits successfully and
ends the fallback chain. An unsupported release, safety limit or processor
failure exits unsuccessfully so the server can try another helper.

Limits are 100 MiB of XML, 50,000 elements, 200,000 parsed nodes, 16 MiB per
Schematron output and 512 KiB per JSON response. At most 100 findings are returned
with errors first. DTDs are prohibited. The server discards native stderr.
Treat reports as private since field values may occur in diagnostics.

## Updating and distributing the helper

The [MPL 2.0](LICENSE) applies to this helper's own source. The upstream components
keep their own licences and notices. No vendor binary or downloaded rule bundle
is checked into this directory. The resulting executable includes SDK wrapper
code and embedded rules. Review redistribution terms before supplying binaries,
preserve the applicable notices and make the required sources available.

- [Saxonica](https://www.saxonica.com/saxon-c/index.html) distributes SaxonC-HE
  primarily under MPL 2.0. Preserve its file-specific secondary licence
  restrictions and the SDK's `notices/` directory, including third-party notices.
- The [OASIS UBL 2.1](https://docs.oasis-open.org/ubl/os-UBL-2.1/UBL-2.1.html)
  runtime schemas retain their OASIS and third-party notices.
- The bundled SchXslt2 transpiler by David Maus includes the MIT notice in
  `content/transpile.xsl`. The JAR is only an archive from which that file is read.
- The CEN Schematrons carry the [EUPL 1.2](https://github.com/ConnectingEurope/eInvoicing-EN16931/blob/validation-1.3.17/LICENSE.txt)
  notice. The Peppol Schematrons retain the upstream OpenPeppol and CEN notices.
  The manifest pins the source revisions and hashes for both releases.

For a new release, add the source hashes to the manifest, extend the build and
release selection, exercise both document types and coordinate the activation
date with the server. An old helper will decline an unknown release.
