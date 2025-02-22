// src/lib.rs
pub mod proto {
    pub mod multieko2_adresar {
        include!("proto/multieko2.adresar.rs");
    }
    pub mod multieko2_common {
        include!("proto/multieko2.common.rs");
    }
    pub mod multieko2_table_structure {
        include!("proto/multieko2.table_structure.rs");
    }
    pub mod multieko2_uctovnictvo {
        include!("proto/multieko2.uctovnictvo.rs");
    }
}
