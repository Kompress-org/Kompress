// build.rs
fn main() -> Result<(), Box<dyn std::error::Error>> {
    tonic_build::configure()
        .build_server(true)
        .file_descriptor_set_path("src/proto/descriptor.bin")
        .compile_protos(
            &["proto/adresar.proto", "proto/uctovnictvo.proto"],
            &["proto"],
        )?;
    Ok(())
}
