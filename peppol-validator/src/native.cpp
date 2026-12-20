// SPDX-License-Identifier: MPL-2.0
// Rust passes only a UTF-8 document element and pinned validation assets.
// Never let native exceptions or processor diagnostics cross the C boundary.
#include <cstddef>
#include <cstring>
#include <memory>
#include <libxml/parser.h>
#include <libxml/xmlschemas.h>
#include <saxonc/SaxonProcessor.h>
#include <saxonc/XdmNode.h>
#include <saxonc/Xslt30Processor.h>
#include <saxonc/XsltExecutable.h>

namespace {
struct Schema { const char *url, *body; };
constexpr Schema schemas[] = {
#include "schemas.inc"
};

xmlParserInput *load_schema(const char *url, const char *, xmlParserCtxt *) {
    for (const auto &schema : schemas) {
        if (url && std::strcmp(url, schema.url) == 0) {
            return xmlNewInputFromString(url, schema.body, XML_INPUT_BUF_STATIC);
        }
    }
    return nullptr;
}

struct SchemaIssue {
    int line;
    int code;
    char message[513];
};

struct Diagnostics {
    SchemaIssue *issues;
    int capacity;
    int count = 0;
};

void report(void *data, const xmlError *error) {
    auto &list = *static_cast<Diagnostics *>(data);
    if (!error || error->level < XML_ERR_ERROR || list.count == list.capacity) return;
    auto &issue = list.issues[list.count++];
    issue.line = error->line;
    issue.code = error->code;
    const char *message = error->message ? error->message : "Invalid UBL document.";
    const auto len = strnlen(message, sizeof(issue.message) - 1);
    std::memcpy(issue.message, message, len);
    issue.message[len] = '\0';
}

using Text = std::unique_ptr<const char, decltype(&SaxonProcessor::deleteString)>;

Text schematron(SaxonProcessor &processor, Xslt30Processor &xslt, XsltExecutable &compiler,
                XdmNode *invoice, const char *rules) {
    std::unique_ptr<XdmNode> source(processor.parseXmlFromString(rules, "UTF-8"));
    if (!source) return Text(nullptr, SaxonProcessor::deleteString);
    Text sheet(compiler.transformToString(source.get()), SaxonProcessor::deleteString);
    if (!sheet) return sheet;
    std::unique_ptr<XsltExecutable> executable(xslt.compileFromString(sheet.get(), "UTF-8"));
    return Text(executable ? executable->transformToString(invoice) : nullptr, SaxonProcessor::deleteString);
}
} // namespace

// Return the number of schema errors, or -1 on a processor failure.
extern "C" int check_schema(const char *xml, const char *schema_url, SchemaIssue *issues,
                            int capacity) noexcept {
    // libxml2 creates new contexts for nested XSD imports. A per-context
    // loader would leave those imports to the default filesystem resolver.
    // This single-request process uses only the embedded allowlist throughout.
    xmlSetExternalEntityLoader(load_schema);
    const auto options = XML_PARSE_NO_XXE | XML_PARSE_NONET | XML_PARSE_NOERROR | XML_PARSE_NOWARNING;
    std::unique_ptr<xmlDoc, decltype(&xmlFreeDoc)> doc(
        xmlReadMemory(xml, static_cast<int>(std::strlen(xml)), nullptr, "UTF-8", options), xmlFreeDoc);
    if (!doc) return -1;

    std::unique_ptr<xmlSchemaParserCtxt, decltype(&xmlSchemaFreeParserCtxt)> parser(
        xmlSchemaNewParserCtxt(schema_url), xmlSchemaFreeParserCtxt);
    if (!parser) return -1;
    std::unique_ptr<xmlSchema, decltype(&xmlSchemaFree)> schema(
        xmlSchemaParse(parser.get()), xmlSchemaFree);
    if (!schema) return -1;

    std::unique_ptr<xmlSchemaValidCtxt, decltype(&xmlSchemaFreeValidCtxt)> validator(
        xmlSchemaNewValidCtxt(schema.get()), xmlSchemaFreeValidCtxt);
    if (!validator) return -1;
    Diagnostics list{issues, capacity};
    xmlSchemaSetValidStructuredErrors(validator.get(), report, &list);
    const int status = xmlSchemaValidateDoc(validator.get(), doc.get());
    if (status < 0 || (status > 0 && list.count == 0)) return -1;
    return list.count;
}

extern "C" bool check_schematrons(const char *xml, const char *transpiler, const char *en,
                                  const char *bis, const char **reports) noexcept {
    try {
        SaxonProcessor processor(false);
        processor.setConfigurationProperty("http://saxon.sf.net/feature/allowedProtocols", "#none");
        processor.setConfigurationProperty("http://saxon.sf.net/feature/allow-external-functions", "false");
        std::unique_ptr<Xslt30Processor> xslt(processor.newXslt30Processor());
        std::unique_ptr<XdmNode> document(processor.parseXmlFromString(xml, "UTF-8"));
        if (!xslt || !document) return false;
        std::unique_ptr<XsltExecutable> compiler(xslt->compileFromString(transpiler, "UTF-8"));
        if (!compiler) return false;
        auto cen = schematron(processor, *xslt, *compiler, document.get(), en);
        auto peppol = schematron(processor, *xslt, *compiler, document.get(), bis);
        if (!cen || !peppol) return false;
        reports[0] = cen.release();
        reports[1] = peppol.release();
        return true;
    } catch (...) {
        return false;
    }
}

extern "C" void release_reports(const char **reports) noexcept {
    SaxonProcessor::deleteString(reports[0]);
    SaxonProcessor::deleteString(reports[1]);
    SaxonProcessor::release();
}
