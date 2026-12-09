use common::field_type::FieldType;

/// Find the phone field associated with a schema field named `<phone>_ext`.
pub fn phone_number_field_index<'a>(
    extension_key: &str,
    extension_type: Option<&FieldType>,
    fields: impl IntoIterator<Item = (&'a str, Option<&'a FieldType>)>,
) -> Option<usize> {
    if !matches!(extension_type, Some(FieldType::PhoneExtension)) {
        return None;
    }
    let number_key = extension_key.strip_suffix("_ext")?;
    fields.into_iter().position(|(key, field_type)| {
        key == number_key && matches!(field_type, Some(FieldType::Phone))
    })
}
