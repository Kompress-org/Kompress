// src/proto/mod.rs
pub mod multieko2 {
    tonic::include_proto!("multieko2");
    
    pub mod adresar {
        tonic::include_proto!("multieko2.adresar");
    }
    
    pub mod uctovnictvo {
        tonic::include_proto!("multieko2.uctovnictvo");
    }

    pub mod common {
        tonic::include_proto!("multieko2.common");
    }

    pub mod table_structure {
        tonic::include_proto!("multieko2.table_structure");
    }

    pub const FILE_DESCRIPTOR_SET: &[u8] = include_bytes!("descriptor.bin");
}
