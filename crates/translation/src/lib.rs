#[cfg(feature = "native")]
#[cxx::bridge(namespace = "subsgen")]
pub mod ffi {
    unsafe extern "C++" {
        include!("bridge.h");
        type Translator;
        fn make_translator(
            path: &str,
            family: &str,
            device: &str,
            threads: usize,
        ) -> Result<UniquePtr<Translator>>;
        fn translate_batch(
            self: Pin<&mut Translator>,
            texts: &[String],
            source: &str,
            target: &str,
        ) -> Result<Vec<String>>;
        fn cancel_translation();
        fn cuda_devices() -> usize;
    }
}
pub fn available() -> bool {
    cfg!(feature = "native")
}
