// src/proto/mod.rs
pub mod multieko2 {
    tonic::include_proto!("multieko2");

    // Include the file descriptor set
    pub const FILE_DESCRIPTOR_SET: &[u8] = include_bytes!("descriptor.bin");
}
