use crate::proto::kompress::table_structure::GetTableImportDescriptorResponse;
use crate::proto::kompress::tables_data::{StageTableDataImportRequest, TableDataImportRow};

use super::{ImportRevision, InvalidValue, TableId};

/// The import contract that rows were prepared for. Both halves come from one
/// descriptor and stay together through every chunk and the commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImportContractRef {
    pub table_id: TableId,
    pub revision: ImportRevision,
}

impl ImportContractRef {
    fn new(table_id: i64, revision: i64) -> Result<Self, InvalidValue> {
        Ok(Self { table_id: table_id.try_into()?, revision: revision.try_into()? })
    }

    /// One chunk of rows prepared for this contract.
    pub fn stage_request(
        self,
        import_id: String,
        table_name: String,
        rows: Vec<TableDataImportRow>,
    ) -> StageTableDataImportRequest {
        StageTableDataImportRequest {
            import_id,
            table_name,
            rows,
            expected_import_revision: self.revision.get(),
            table_id: self.table_id.get(),
        }
    }
}

impl TryFrom<&GetTableImportDescriptorResponse> for ImportContractRef {
    type Error = InvalidValue;

    fn try_from(descriptor: &GetTableImportDescriptorResponse) -> Result<Self, InvalidValue> {
        Self::new(descriptor.table_id, descriptor.import_revision)
    }
}

impl TryFrom<&StageTableDataImportRequest> for ImportContractRef {
    type Error = InvalidValue;

    fn try_from(request: &StageTableDataImportRequest) -> Result<Self, InvalidValue> {
        Self::new(request.table_id, request.expected_import_revision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_staged_chunk_names_the_table_and_the_revision_of_its_descriptor() {
        let contract = ImportContractRef::try_from(&GetTableImportDescriptorResponse {
            table_id: 41, import_revision: 6, ..Default::default()
        }).unwrap();
        let chunk = contract.stage_request("import".into(), "sklad".into(), Vec::new());
        assert_eq!((chunk.table_id, chunk.expected_import_revision), (41, 6));
        assert_eq!(ImportContractRef::try_from(&chunk), Ok(contract));
    }

    #[test]
    fn a_chunk_that_names_the_table_only_by_its_name_is_refused() {
        let chunk = StageTableDataImportRequest {
            table_name: "sklad".into(), expected_import_revision: 6, ..Default::default()
        };
        assert_eq!(ImportContractRef::try_from(&chunk), Err(InvalidValue::TableId));
        let chunk = StageTableDataImportRequest { table_id: 41, ..Default::default() };
        assert_eq!(ImportContractRef::try_from(&chunk), Err(InvalidValue::ImportRevision));
    }

    #[test]
    fn a_recreated_table_with_the_same_revision_is_another_contract() {
        let of = |table_id| ImportContractRef::new(table_id, 1).unwrap();
        assert_ne!(of(41), of(42));
    }
}
