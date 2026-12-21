"""Validate the XML produced by sk_invoice_standalone_tables_to_reviewed_xml.

Use the same pinned assets as the native validator. No network or provider is
involved. Run with the directory containing cases.json and the rules directory.
"""

import hashlib
import json
from pathlib import Path
import sys
import tempfile
from zipfile import ZipFile

from lxml import etree
from saxonche import PySaxonProcessor


def validate(cases, rules):
    manifest = json.loads((Path(__file__).parents[1] / "peppol-rules.json").read_text())
    for name, metadata in manifest.items():
        if hashlib.sha256((rules / name).read_bytes()).hexdigest() != metadata["sha256"]:
            raise ValueError(f"Unexpected rules asset {name}")
    samples = json.loads((cases / "cases.json").read_text())["cases"]
    files = [cases / f"case-{i}.xml" for i, sample in enumerate(samples) if sample["valid"]]
    if not files:
        raise ValueError("No positive invoices supplied")
    with tempfile.TemporaryDirectory() as directory:
        with ZipFile(rules / "UBL-2.1.zip") as ubl:
            for name in ubl.namelist():
                if name.startswith("xsdrt/") and name.endswith(".xsd"):
                    ubl.extract(name, directory)
        schema = etree.XMLSchema(etree.parse(str(Path(directory) / "xsdrt/maindoc/UBL-Invoice-2.1.xsd")))
        for file in files:
            schema.assertValid(etree.parse(str(file)))
    print(f"UBL 2.1 XSD accepted {len(files)} invoices")
    with ZipFile(rules / "SchXslt2-1.11.4.jar") as jar:
        transpiler = jar.read("content/transpile.xsl").decode("utf-8-sig")
    errors = []
    with PySaxonProcessor(license=False) as processor:
        xslt = processor.new_xslt30_processor()
        compiler = xslt.compile_stylesheet(stylesheet_text=transpiler)
        for name in manifest:
            if not name.endswith(".sch"):
                continue
            ruleset = processor.parse_xml(xml_file_name=str(rules / name))
            stylesheet = compiler.transform_to_string(xdm_node=ruleset)
            validator = xslt.compile_stylesheet(stylesheet_text=stylesheet)
            findings = []
            for file in files:
                result = validator.transform_to_string(source_file=str(file))
                report = etree.fromstring(result.encode())
                for issue in report.iterfind(".//{http://purl.oclc.org/dsdl/svrl}failed-assert"):
                    finding = f"{file.name} {issue.get('id')} {issue.get('flag')}"
                    findings.append(finding)
                    if issue.get("flag") != "warning":
                        errors.append(finding)
            print(name, len(files), "invoices", len(findings), "findings", *findings)
    if errors:
        raise AssertionError(errors)


if __name__ == "__main__":
    validate(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
