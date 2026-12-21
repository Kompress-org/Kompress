"""Validate the XML produced by sk_invoice_standalone_tables_to_reviewed_xml.

Use the same pinned assets as the native validator. No network or provider is
involved. Run with the directory containing cases.json and the rules directory.
"""

import hashlib
import json
from pathlib import Path, PurePosixPath
import sys
import tempfile
from zipfile import ZipFile

from lxml import etree

SVRL = "{http://purl.oclc.org/dsdl/svrl}"


def parser():
    return etree.XMLParser(resolve_entities=False, no_network=True, load_dtd=False)


def safe_path(root, name):
    path = PurePosixPath(name)
    if not name or path.is_absolute() or "\\" in name or ":" in name or ".." in path.parts:
        raise ValueError(f"Unsafe asset path {name}")
    target = (root / name).resolve()
    if not target.is_relative_to(root.resolve()):
        raise ValueError(f"Asset outside directory {name}")
    return target


def findings(result):
    if not result:
        raise ValueError("Missing validation report")
    report = etree.fromstring(result.encode(), parser())
    if (report.tag != SVRL + "schematron-output" or report.get("phase") != "#ALL"
            or report.find(SVRL + "fired-rule") is None):
        raise ValueError("Incomplete Schematron report")
    issues = []
    for element in report.iter():
        if element.tag in (SVRL + "error", SVRL + "skipped-assert", SVRL + "successful-report"):
            raise ValueError(f"Unexpected Schematron result {element.tag}")
        if element.tag != SVRL + "failed-assert":
            continue
        key = element.get("id", "")
        flag = element.get("flag")
        text = element.find(SVRL + "text")
        if (not key.strip() or len(key.encode()) > 128 or flag not in ("fatal", "warning")
                or text is None or not "".join(text.itertext()).strip()):
            raise ValueError("Malformed Schematron assertion")
        issues.append((key, flag))
    return issues


def accepted_files(cases):
    samples = json.loads((cases / "cases.json").read_text())["cases"]
    files = []
    for i, sample in enumerate(samples):
        path = cases / f"case-{i}.xml"
        if sample["valid"] is True:
            files.append(safe_path(cases, path.name))
        elif sample["valid"] is not False or path.exists() or path.is_symlink():
            raise ValueError(f"Unexpected output for rejected case {i}")
    if not files:
        raise ValueError("No positive invoices supplied")
    return files


def validate(cases, rules):
    manifest = json.loads((Path(__file__).parents[1] / "peppol-rules.json").read_text())
    assets = {}
    for name, metadata in manifest.items():
        path = safe_path(rules, name)
        if path.name != name or hashlib.sha256(path.read_bytes()).hexdigest() != metadata["sha256"]:
            raise ValueError(f"Unexpected rules asset {name}")
        assets[name] = path
    schematrons = [path for path in assets.values() if path.suffix == ".sch"]
    if not schematrons:
        raise ValueError("No Schematrons supplied")
    files = accepted_files(cases)
    with tempfile.TemporaryDirectory() as directory:
        with ZipFile(assets["UBL-2.1.zip"]) as ubl:
            for name in ubl.namelist():
                if name.startswith("xsdrt/") and name.endswith(".xsd"):
                    target = safe_path(Path(directory), name)
                    target.parent.mkdir(parents=True, exist_ok=True)
                    target.write_bytes(ubl.read(name))
        schema_file = Path(directory) / "xsdrt/maindoc/UBL-Invoice-2.1.xsd"
        schema = etree.XMLSchema(etree.parse(str(schema_file), parser()))
        for file in files:
            invoice = etree.parse(str(file), parser())
            if invoice.docinfo.doctype:
                raise ValueError(f"Unexpected document type in {file.name}")
            schema.assertValid(invoice)
    print(f"UBL 2.1 XSD accepted {len(files)} invoices")
    with ZipFile(assets["SchXslt2-1.11.4.jar"]) as jar:
        transpiler = jar.read("content/transpile.xsl").decode("utf-8-sig")
    from saxonche import PySaxonProcessor
    errors = []
    with PySaxonProcessor(license=False) as processor:
        xslt = processor.new_xslt30_processor()
        compiler = xslt.compile_stylesheet(stylesheet_text=transpiler)
        for path in schematrons:
            ruleset = processor.parse_xml(xml_file_name=str(path))
            stylesheet = compiler.transform_to_string(xdm_node=ruleset)
            if not stylesheet:
                raise ValueError(f"Failed to compile {path.name}")
            validator = xslt.compile_stylesheet(stylesheet_text=stylesheet)
            reports = []
            for file in files:
                result = validator.transform_to_string(source_file=str(file))
                for key, flag in findings(result):
                    finding = f"{file.name} {key} {flag}"
                    reports.append(finding)
                    if flag == "fatal":
                        errors.append(finding)
            print(path.name, len(files), "invoices", len(reports), "findings", *reports)
    if errors:
        raise AssertionError(errors)


if __name__ == "__main__":
    validate(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
