// common/src/lib.rs

pub mod search;

pub mod proto {
    pub mod multieko2 {
        pub mod adresar {
            include!("proto/multieko2.adresar.rs");
        }
        pub mod auth {
            include!("proto/multieko2.auth.rs");
        }
        pub mod common {
            include!("proto/multieko2.common.rs");
        }
        pub mod table_structure {
            include!("proto/multieko2.table_structure.rs");
        }
        pub mod uctovnictvo {
            include!("proto/multieko2.uctovnictvo.rs");
        }
        pub mod table_definition {
            include!("proto/multieko2.table_definition.rs");
        }
        pub mod tables_data {
            include!("proto/multieko2.tables_data.rs");
        }
        pub mod table_script {
            include!("proto/multieko2.table_script.rs");
        }
        pub mod search {
            include!("proto/multieko2.search.rs");
        }
        pub const FILE_DESCRIPTOR_SET: &[u8] =
            include_bytes!("proto/descriptor.bin");
    }
}
