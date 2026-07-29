use super::state::AddTablePageState;

const ADMIN_CSS: &str = include_str!("../../../static/admin.css");

pub(crate) fn render_page(page: &AddTablePageState) -> String {
    let options = page
        .profiles
        .iter()
        .map(|profile| {
            format!(
                "<option value=\"{}\" {}>{}</option>",
                crate::escape_html(profile),
                if page.form.profile_name == *profile { "selected" } else { "" },
                crate::escape_html(profile),
            )
        })
        .collect::<String>();
    let error = page
        .error
        .as_deref()
        .map(render_submission_error)
        .unwrap_or_default();
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Add table</title><script src=\"https://cdn.jsdelivr.net/npm/htmx.org@2/dist/htmx.min.js\"></script><style>{ADMIN_CSS}</style></head><body><header class=\"topbar\"><div><strong>Komp Accounting</strong></div><nav><a href=\"/admin\">Admin</a><a href=\"/\">Analytics</a></nav></header><main class=\"form-main\"><a class=\"back-link\" href=\"/admin\">← Admin panel</a><section class=\"form-card\"><p class=\"eyebrow\">Table definition</p><h1>Add table</h1><p>Create a table through the existing gRPC table-definition service.</p><form hx-post=\"/admin/tables\" hx-target=\"#submission-status\" hx-swap=\"innerHTML\" hx-disabled-elt=\"button[type=submit]\"><div class=\"form-grid\"><label>Profile<select name=\"profile_name\" required><option value=\"\">Choose a profile</option>{options}</select></label><label>Table name<input name=\"table_name\" value=\"{}\" required placeholder=\"invoices\"></label><label class=\"wide\">Columns<textarea name=\"columns\" rows=\"9\" required placeholder=\"number: text:indexed&#10;issued_on: date&#10;stock: int:quantity-ledger\">{}</textarea><small>One per line: <code>name: type: optional flags</code>. Flags: indexed, half-up, quantity-ledger.</small></label><label>Additional indexed columns<input name=\"indexed_columns\" value=\"{}\" placeholder=\"number, issued_on\"></label><label>Base currency<input name=\"base_currency\" value=\"{}\" maxlength=\"3\" placeholder=\"EUR\"></label><label>Required links<input name=\"required_links\" value=\"{}\" placeholder=\"customer, address\"></label><label>Optional links<input name=\"optional_links\" value=\"{}\" placeholder=\"project\"></label><label>Row display columns<input name=\"row_display_columns\" value=\"{}\" placeholder=\"name, ico\"></label></div><div id=\"submission-status\" aria-live=\"polite\">{error}</div><div class=\"form-actions\"><a href=\"/admin\">Cancel</a><button type=\"submit\">Create table</button></div></form></section></main></body></html>",
        crate::escape_html(&page.form.table_name),
        crate::escape_html(&page.form.columns),
        crate::escape_html(&page.form.indexed_columns),
        crate::escape_html(&page.form.base_currency),
        crate::escape_html(&page.form.required_links),
        crate::escape_html(&page.form.optional_links),
        crate::escape_html(&page.form.row_display_columns),
    )
}

pub(crate) fn render_submission_error(message: &str) -> String {
    format!(
        "<div class=\"form-error\"><strong>Could not create the table</strong><p>{}</p></div>",
        crate::escape_html(message),
    )
}
