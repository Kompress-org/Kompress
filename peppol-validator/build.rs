// SPDX-License-Identifier: MPL-2.0
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::{env, fs};
use zip::ZipArchive;

fn directory(name: &str) -> PathBuf {
    println!("cargo:rerun-if-env-changed={name}");
    let path =
        env::var_os(name).unwrap_or_else(|| panic!("Set {name}, see peppol-validator/README.md"));
    fs::canonicalize(path).unwrap_or_else(|_| panic!("Cannot open {name}"))
}

fn embed_rules(out: &Path) {
    // The pinned manifest is part of the checkout, never supplied by a caller.
    const MANIFEST: &str = include_str!("../packaging/peppol-rules.json");
    println!("cargo:rerun-if-changed=../packaging/peppol-rules.json");
    let inputs: serde_json::Value = serde_json::from_str(MANIFEST).unwrap();
    let rules = directory("KOMPRESS_PEPPOL_RULES");
    let verified = |name: &str| {
        let path = rules.join(name);
        println!("cargo:rerun-if-changed={}", path.display());
        let bytes = fs::read(&path).unwrap_or_else(|_| panic!("Missing {name}"));
        let hash = format!("{:x}", Sha256::digest(&bytes));
        assert_eq!(
            hash,
            inputs[name]["sha256"].as_str().unwrap(),
            "Unexpected {name}"
        );
        bytes
    };

    let mut schemas = fs::File::create(out.join("schemas.inc")).unwrap();
    let mut zip = ZipArchive::new(Cursor::new(verified("UBL-2.1.zip"))).unwrap();
    for index in 0..zip.len() {
        let mut file = zip.by_index(index).unwrap();
        let name = file.name().to_owned();
        if (name.starts_with("xsdrt/common/") && name.ends_with(".xsd"))
            || matches!(
                name.as_str(),
                "xsdrt/maindoc/UBL-Invoice-2.1.xsd" | "xsdrt/maindoc/UBL-CreditNote-2.1.xsd"
            )
        {
            let mut xml = String::new();
            file.read_to_string(&mut xml).unwrap();
            assert!(!xml.contains(")XSD\""));
            writeln!(schemas, r#"{{"file:///{name}", R"XSD({xml})XSD"}},"#).unwrap();
        }
    }

    let mut compiler = ZipArchive::new(Cursor::new(verified("SchXslt2-1.11.4.jar"))).unwrap();
    let mut style = String::new();
    compiler
        .by_name("content/transpile.xsl")
        .unwrap()
        .read_to_string(&mut style)
        .unwrap();
    fs::write(out.join("transpile.xsl"), style).unwrap();
    for release in ["3.0.22", "3.1.0"] {
        for layer in ["en16931", "peppol"] {
            let name = format!("{release}-{layer}.sch");
            fs::write(out.join(&name), verified(&name)).unwrap();
        }
    }
}

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    embed_rules(&out);
    let sdk = directory("SAXONC_HOME");
    // Match the C++ ABI of the shim by using the SDK's own wrapper sources,
    // as recommended by Saxonica. Only the HE core is dynamically linked.
    let src = sdk.join("src/lib");
    println!("cargo:rerun-if-changed={}", src.display());
    for path in [
        "SaxonCHE/include",
        "SaxonCCoreHE/include",
        "SaxonCCoreHE/lib",
    ] {
        println!("cargo:rerun-if-changed={}", sdk.join(path).display());
    }
    println!("cargo:rerun-if-changed=src/native.cpp");
    let mut native = cc::Build::new();
    native
        .include(sdk.join("SaxonCHE/include"))
        .include(sdk.join("SaxonCCoreHE/include"))
        .define("SAXONC_STATIC_DEFINE", None)
        .warnings(false);
    let xml = pkg_config::Config::new()
        .atleast_version("2.14")
        .cargo_metadata(false)
        .probe("libxml-2.0")
        .unwrap();
    native
        .clone()
        .cpp(true)
        .std("c++17")
        .includes(xml.include_paths)
        .include(&out)
        .file("src/native.cpp")
        .files(
            [
                "CPPUserFunctionHandler",
                "DocumentBuilder",
                "SaxonApiException",
                "SaxonProcessor",
                "SchemaValidator",
                "XPathProcessor",
                "XQueryProcessor",
                "XdmArray",
                "XdmAtomicValue",
                "XdmFunctionItem",
                "XdmItem",
                "XdmMap",
                "XdmNode",
                "XdmValue",
                "Xslt30Processor",
                "XsltExecutable",
                "XsdCompiler",
                "XsdSchema",
            ]
            .map(|stem| src.join(format!("{stem}.cpp"))),
        )
        .compile("validator");
    native
        .files(
            [
                "SaxonCGlue.c",
                "SaxonCProcessor.c",
                "SaxonCXPath.c",
                "saxonc_version.c",
            ]
            .map(|name| src.join(name)),
        )
        .compile("saxon_c");
    pkg_config::probe_library("libxml-2.0").unwrap();
    let lib = sdk.join("SaxonCCoreHE/lib");
    println!("cargo:rustc-link-search=native={}", lib.display());
    println!("cargo:rustc-link-lib=dylib=saxonc-core-he");
    // Kompress launches the helper without inheriting LD_LIBRARY_PATH.
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}", lib.display());
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        // The vendor core also needs libz. ELF RUNPATH only locates direct
        // dependencies, which matters on hosts without system libraries.
        let zlib = pkg_config::probe_library("zlib").unwrap();
        for dir in zlib.link_paths {
            println!("cargo:rustc-link-arg=-Wl,-rpath,{}", dir.display());
        }
        println!("cargo:rustc-link-arg=-Wl,--push-state,--no-as-needed,-lz,--pop-state");
    }
}
