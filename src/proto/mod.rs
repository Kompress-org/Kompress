// src/proto/mod.rs
pub mod multieko2 {
    tonic::include_proto!("multieko2");
    pub mod uctovnictvo {
        tonic::include_proto!("multieko2.uctovnictvo");
    }

    // Include the file descriptor set
    pub const FILE_DESCRIPTOR_SET: &[u8] = include_bytes!("descriptor.bin");
}
