use rustler::types::binary;
use rustler::{ListIterator, MapIterator, NifStruct, Term};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use typst::diag::{FileError, FileResult, PackageError, PackageResult};
use typst::ecow::eco_format;
use typst::foundations::{Array, Dict, Str, Value};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::package::PackageSpec;
use typst::syntax::{FileId, Source, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt};
use typst_kit::fonts::{self, FontPath, FontSource, FontStore};
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards};
use typst_render::RenderOptions;
/// A File that will be stored in the HashMap.
#[derive(Clone, Debug)]
struct FileEntry {
    bytes: Bytes,
    source: Option<Source>,
}

rustler::atoms! {
    ok,
    error,
}

impl FileEntry {
    fn new(bytes: Vec<u8>, source: Option<Source>) -> Self {
        Self {
            bytes: Bytes::new(bytes),
            source,
        }
    }

    fn source(&mut self, id: FileId) -> FileResult<Source> {
        let source = if let Some(source) = &self.source {
            source
        } else {
            let contents = std::str::from_utf8(&self.bytes).map_err(|_| FileError::InvalidUtf8)?;
            let contents = contents.trim_start_matches('\u{feff}');
            let source = Source::new(id, contents.into());
            self.source.insert(source)
        };
        Ok(source.clone())
    }
}

/// The system and embedded fonts, scanned once per OS process.
///
/// Scanning parses every font installed on the machine, which costs far more
/// than compiling a small document. Only metadata and paths are kept for system
/// fonts. This store's own `font` method must not be used, because it would keep
/// each loaded font file in memory for the life of the BEAM.
fn base_fonts() -> &'static FontStore {
    // Unlike `LazyLock`, a panic while scanning leaves this empty, so the next
    // compile tries again.
    static BASE_FONTS: OnceLock<FontStore> = OnceLock::new();
    BASE_FONTS.get_or_init(|| {
        let mut store = FontStore::new();
        store.extend(fonts::system());
        store.extend(fonts::embedded());
        store
    })
}

/// The fonts one compile can use: the shared base fonts, then its own extras.
/// Font files are loaded on first use and freed with the compile.
struct CompileFonts {
    base: &'static FontStore,
    extra: Vec<FontPath>,
    /// Base and extra fonts together, or `None` when there are no extras.
    book: Option<LazyHash<FontBook>>,
    loaded: Vec<OnceLock<Option<Font>>>,
}

impl CompileFonts {
    fn new(extra_directories: &[String]) -> Self {
        let base = base_fonts();
        let mut extra = Vec::new();
        let mut book = None;

        for directory in extra_directories {
            for (path, info) in fonts::scan(Path::new(directory)) {
                book.get_or_insert_with(|| base.book().clone()).push(info);
                extra.push(path);
            }
        }

        let base_len = (0..)
            .take_while(|&index| base.source(index).is_some())
            .count();
        let extra_len = extra.len();
        Self {
            base,
            extra,
            book,
            loaded: std::iter::repeat_with(OnceLock::new)
                .take(base_len + extra_len)
                .collect(),
        }
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.book.as_ref().unwrap_or(self.base.book())
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.loaded
            .get(index)?
            .get_or_init(|| match self.base.source(index) {
                Some(source) => source.load(),
                None => {
                    let base_len = self.loaded.len() - self.extra.len();
                    self.extra.get(index - base_len)?.load()
                }
            })
            .clone()
    }
}

struct ImprintorNifWorld {
    root: PathBuf,
    source: Source,
    library: LazyHash<Library>,
    fonts: CompileFonts,
    files: Arc<Mutex<HashMap<FileId, FileEntry>>>,
    time: time::OffsetDateTime,
    cache_directory: PathBuf,
}
#[derive(NifStruct)]
#[module = "Imprintor.Config"]
pub struct ImprintorConfig<'a> {
    source_document: String,
    extra_fonts: Option<Vec<String>>,
    data: Option<Term<'a>>,
    root_directory: String,
    pdf_standard: Option<String>,
    pdf_tagged: Option<bool>,
    ppi: Option<f64>,
}

impl ImprintorNifWorld {
    fn new(config: ImprintorConfig) -> Self {
        let root = PathBuf::from(config.root_directory);

        let fonts = CompileFonts::new(config.extra_fonts.as_deref().unwrap_or_default());

        let mut dict = Dict::new();

        if let Some(elixir_data) = config.data {
            let typst_value = typst_values_from_elxiir(elixir_data);

            dict.insert("elixir_data".into(), typst_value);
        }

        let library = Library::builder().with_inputs(dict).build();

        let cache_directory = std::env::var_os("CACHE_DIRECTORY")
            .map(|os_path| os_path.into())
            .unwrap_or(std::env::temp_dir());

        Self {
            source: Source::detached(config.source_document),
            fonts,
            time: time::OffsetDateTime::now_utc(),
            library: LazyHash::new(library),
            files: Arc::new(Mutex::new(HashMap::new())),
            root,
            cache_directory,
        }
    }

    /// Helper to handle file requests.
    ///
    /// Requests will be either in packages or a local file.
    fn file(&self, id: FileId) -> FileResult<FileEntry> {
        let mut files = self.files.lock().map_err(|_| FileError::AccessDenied)?;
        if let Some(entry) = files.get(&id) {
            return Ok(entry.clone());
        }
        let path = match id.root() {
            VirtualRoot::Package(package) => {
                // Fetching file from package
                let package_dir = self.download_package(package)?;
                id.vpath().realize(&package_dir)
            }
            VirtualRoot::Project => {
                // Fetching file from disk
                id.vpath().realize(&self.root)
            }
        }
        .map_err(|_| FileError::AccessDenied)?;

        let content = std::fs::read(&path).map_err(|error| FileError::from_io(error, &path))?;
        Ok(files
            .entry(id)
            .or_insert(FileEntry::new(content, None))
            .clone())
    }

    /// Downloads the package and returns the system path of the unpacked package.
    fn download_package(&self, package: &PackageSpec) -> PackageResult<PathBuf> {
        let package_subdir = format!("{}/{}/{}", package.namespace, package.name, package.version);
        let path = self.cache_directory.join(package_subdir);

        if is_unpacked_package(&path) {
            return Ok(path);
        }

        eprintln!("downloading {package}");
        let url = format!(
            "https://packages.typst.org/{}/{}-{}.tar.gz",
            package.namespace, package.name, package.version,
        );

        let agent = http_agent();
        let mut response = retry(|| {
            let response = agent
                .get(&url)
                .call()
                .map_err(|error| eco_format!("{error}"))?;

            let status = response.status();
            if !http_successful(status.into()) {
                return Err(eco_format!(
                    "response returned unsuccessful status code {status}",
                ));
            }

            Ok(response)
        })
        .map_err(|error| PackageError::NetworkFailed(Some(error)))?;

        let compressed_archive = response
            .body_mut()
            .read_to_vec()
            .map_err(|error| PackageError::NetworkFailed(Some(eco_format!("{error}"))))?;

        let raw_archive = zune_inflate::DeflateDecoder::new(&compressed_archive)
            .decode_gzip()
            .map_err(|error| PackageError::MalformedArchive(Some(eco_format!("{error}"))))?;

        install_package_archive(&raw_archive, &path)?;

        Ok(path)
    }
}

/// Every Typst package ships a `typst.toml` manifest, so its presence marks a
/// complete unpack. A bare directory is not enough: OS temp cleaners can empty
/// the cache while leaving the directories behind.
fn is_unpacked_package(path: &Path) -> bool {
    path.join("typst.toml").is_file()
}

/// Unpacks into a staging directory and renames it into place, so a crash or
/// a concurrent compile never sees a half-written package at `path`.
fn install_package_archive(raw_archive: &[u8], path: &Path) -> PackageResult<()> {
    static STAGING_COUNTER: AtomicUsize = AtomicUsize::new(0);

    let malformed =
        |error: std::io::Error| PackageError::MalformedArchive(Some(eco_format!("{error}")));

    let parent = path.parent().ok_or_else(|| {
        PackageError::Other(Some(eco_format!("invalid package path {}", path.display())))
    })?;
    std::fs::create_dir_all(parent)
        .map_err(|error| PackageError::Other(Some(eco_format!("{error}"))))?;

    let staging = parent.join(format!(
        ".{}.{}-{}.partial",
        path.file_name().unwrap_or_default().to_string_lossy(),
        std::process::id(),
        STAGING_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));

    if let Err(error) = tar::Archive::new(raw_archive).unpack(&staging) {
        _ = std::fs::remove_dir_all(&staging);
        return Err(malformed(error));
    }

    if !is_unpacked_package(&staging) {
        _ = std::fs::remove_dir_all(&staging);
        return Err(PackageError::MalformedArchive(Some(eco_format!(
            "archive does not contain typst.toml"
        ))));
    }

    if path.exists() && !is_unpacked_package(path) {
        _ = std::fs::remove_dir_all(path);
    }

    match std::fs::rename(&staging, path) {
        Ok(()) => Ok(()),
        // Another compile installed the package first; keep theirs.
        Err(_) if is_unpacked_package(path) => {
            _ = std::fs::remove_dir_all(&staging);
            Ok(())
        }
        Err(error) => {
            _ = std::fs::remove_dir_all(&staging);
            Err(PackageError::Other(Some(eco_format!("{error}"))))
        }
    }
}

fn retry<T, E>(mut f: impl FnMut() -> Result<T, E>) -> Result<T, E> {
    if let Ok(ok) = f() {
        Ok(ok)
    } else {
        f()
    }
}

/// The crypto provider is set on the agent rather than installed as the rustls
/// process default, because other NIFs in the same BEAM may use rustls too.
///
/// rustls deprecates ring only for its lack of post-quantum key exchange. That
/// protects long-lived secrets, and this agent only downloads public packages.
#[allow(deprecated)]
fn http_agent() -> ureq::Agent {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let tls_config = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(provider)
        .build();

    ureq::Agent::config_builder()
        .tls_config(tls_config)
        .build()
        .new_agent()
}

fn http_successful(status: u16) -> bool {
    // 2XX
    status / 100 == 2
}

fn typst_values_from_elxiir(term: Term) -> typst::foundations::Value {
    match term.get_type() {
        rustler::TermType::Atom => {
            let atom = term.atom_to_string().unwrap();
            Value::Str(atom.into())
        }
        rustler::TermType::Binary => {
            let string: &str = term.decode().unwrap();
            Value::Str(string.into())
        }
        rustler::TermType::List => {
            let list: ListIterator = term.decode().unwrap();
            let typst_array: Array = list.map(typst_values_from_elxiir).collect();
            Value::Array(typst_array)
        }
        rustler::TermType::Tuple => {
            let tuple: (Term, Term) = term.decode().unwrap();

            if tuple.0.get_type() == rustler::TermType::Atom
                && tuple.0.atom_to_string().is_ok_and(|atom| atom == "bytes")
            {
                let binary: binary::Binary = tuple.1.decode().unwrap();
                Value::Bytes(Bytes::new(binary.to_vec()))
            } else {
                Value::None
            }
        }
        rustler::TermType::Map => {
            let map: MapIterator = term.decode().unwrap();
            let mut dict = Dict::new();

            for (key, value) in map {
                let key: Str = match key.get_type() {
                    rustler::TermType::Atom => key.atom_to_string().unwrap().into(),
                    rustler::TermType::Binary => key.decode::<&str>().unwrap().into(),
                    _ => continue, // Skip unsupported key types
                };
                dict.insert(key, typst_values_from_elxiir(value));
            }
            Value::Dict(dict)
        }
        rustler::TermType::Integer => {
            let int: i64 = term.decode().unwrap();
            Value::Int(int)
        }
        rustler::TermType::Float => {
            let float: f64 = term.decode().unwrap();
            Value::Float(float)
        }
        _ => Value::None, // Handle other types as needed
    }
}

/// This is the interface we have to implement such that `typst` can compile it.
///
/// I have tried to keep it as minimal as possible
impl typst::World for ImprintorNifWorld {
    /// Standard library.
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    /// Metadata about all known Books.
    fn book(&self) -> &LazyHash<FontBook> {
        self.fonts.book()
    }

    /// Accessing the main source file.
    fn main(&self) -> FileId {
        self.source.id()
    }

    /// Accessing a specified source file (based on `FileId`).
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.source.id() {
            Ok(self.source.clone())
        } else {
            self.file(id)?.source(id)
        }
    }

    /// Accessing a specified file (non-file).
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.file(id).map(|file| file.bytes.clone())
    }

    /// Accessing a specified font per index of font book.
    fn font(&self, id: usize) -> Option<Font> {
        self.fonts.font(id)
    }

    /// Get the current date.
    ///
    /// Optionally, an offset in hours is given.
    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        let offset = offset.map(|offset| offset.hours() as i64).unwrap_or(0);
        let offset = time::UtcOffset::from_hms(offset.try_into().ok()?, 0, 0).ok()?;
        let time = self.time.checked_to_offset(offset)?;
        Some(Datetime::Date(time.date()))
    }
}

/// Typst memoizes compile and export work in a process-wide cache (`comemo`)
/// that only shrinks when the host calls `comemo::evict`. Without eviction,
/// entries accumulate for the life of the BEAM, in native memory the VM can't
/// see or reclaim. Every compile in the process shares the cache, and Typst
/// relies on it between its own layout passes, so evicting entries a running
/// compile still needs forces it to redo that work.
///
/// Each `evict(max_age)` adds one to every entry's age and drops entries whose
/// age is then above `max_age`; a cache hit resets an entry's age to zero.
/// Evicting with `max_age` set to the number of evictions since the oldest
/// running compile started therefore keeps everything a running compile has
/// used, and drops the rest. With nothing running, that is `evict(0)`.
#[derive(Default)]
struct Evictions {
    count: usize,
    /// Start generation -> compiles that started then and are still running.
    running: BTreeMap<usize, usize>,
}

impl Evictions {
    /// Records a starting compile and returns its start generation.
    fn start(&mut self) -> usize {
        *self.running.entry(self.count).or_default() += 1;
        self.count
    }

    /// Records a finished compile and returns `max_age` for the eviction that
    /// follows it.
    fn finish(&mut self, start: usize) -> usize {
        if let Entry::Occupied(mut running) = self.running.entry(start) {
            *running.get_mut() -= 1;
            if *running.get() == 0 {
                running.remove();
            }
        }
        self.count += 1;
        let oldest = self.running.keys().next().copied().unwrap_or(self.count);
        self.count - oldest
    }
}

static EVICTIONS: Mutex<Evictions> = Mutex::new(Evictions {
    count: 0,
    running: BTreeMap::new(),
});

fn evictions() -> MutexGuard<'static, Evictions> {
    // Every update completes before the lock is released, so a poisoned lock
    // still holds consistent counts.
    EVICTIONS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Registers a running compile, and evicts the cache when dropped.
struct CompileGuard {
    start: usize,
}

impl CompileGuard {
    fn enter() -> Self {
        Self {
            start: evictions().start(),
        }
    }
}

impl Drop for CompileGuard {
    fn drop(&mut self) {
        let mut evictions = evictions();
        // Evicting under the lock keeps comemo's ages in step with `count`.
        typst::comemo::evict(evictions.finish(self.start));
    }
}

/// Builds a world from `config`, compiles it, and passes the document to
/// `export`. Every NIF that runs Typst must go through here, so that the
/// compile is tracked and the cache is evicted afterwards.
fn compile_with<T>(
    config: ImprintorConfig,
    export: impl FnOnce(&PagedDocument) -> Result<T, String>,
) -> Result<T, String> {
    let document = {
        // Declared first so it drops last, after the world, and also on early
        // returns and panics.
        let _guard = CompileGuard::enter();
        let world = ImprintorNifWorld::new(config);
        compile_document(&world)?
    };

    // Export reuses almost nothing that layout cached, so it runs under its own
    // guard. That lets the layout cache be freed before export allocates.
    let _guard = CompileGuard::enter();
    // Rebound so that it drops before the guard evicts.
    let document = document;
    export(&document)
}

/// Compiles the world's source into a paged document, formatting any
/// diagnostics into a single error string on failure.
fn compile_document(world: &ImprintorNifWorld) -> Result<PagedDocument, String> {
    match typst::compile::<PagedDocument>(world).output {
        Ok(document) => Ok(document),
        Err(errors) => {
            let error_msg = errors
                .iter()
                .map(|e| format!("{:?}", e))
                .collect::<Vec<_>>()
                .join(", ");
            Err(format!("Compilation failed: {}", error_msg))
        }
    }
}

#[rustler::nif(schedule = "DirtyCpu")]
fn typst_to_pdf<'a>(
    env: rustler::Env<'a>,
    config: ImprintorConfig,
) -> Result<rustler::Binary<'a>, String> {
    let pdf_options = build_pdf_options(config.pdf_standard.as_deref(), config.pdf_tagged)?;
    let pdf_bytes = compile_with(config, |document| {
        Ok(typst_pdf::pdf(document, &pdf_options).unwrap())
    })?;

    let mut binary = rustler::OwnedBinary::new(pdf_bytes.len()).unwrap();
    binary.as_mut_slice().copy_from_slice(&pdf_bytes);
    Ok(binary.release(env))
}

#[rustler::nif(schedule = "DirtyCpu")]
fn typst_to_pdf_file<'a>(config: ImprintorConfig, output_path: String) -> Result<String, String> {
    let pdf_options = build_pdf_options(config.pdf_standard.as_deref(), config.pdf_tagged)?;
    let pdf_bytes = compile_with(config, |document| {
        Ok(typst_pdf::pdf(document, &pdf_options).unwrap())
    })?;

    std::fs::write(&output_path, pdf_bytes).map_err(|err| err.to_string())?;
    Ok(output_path)
}

#[rustler::nif(schedule = "DirtyCpu")]
fn typst_to_png<'a>(
    env: rustler::Env<'a>,
    config: ImprintorConfig,
) -> Result<Vec<rustler::Binary<'a>>, String> {
    let ppi = config.ppi;
    let pages = compile_with(config, |document| render_document_to_pngs(document, ppi))?;

    pages
        .into_iter()
        .map(|png_bytes| {
            let mut binary = rustler::OwnedBinary::new(png_bytes.len()).unwrap();
            binary.as_mut_slice().copy_from_slice(&png_bytes);
            Ok(binary.release(env))
        })
        .collect()
}

#[rustler::nif(schedule = "DirtyCpu")]
fn typst_to_png_file(config: ImprintorConfig, output_path: String) -> Result<Vec<String>, String> {
    let ppi = config.ppi;
    let pages = compile_with(config, |document| render_document_to_pngs(document, ppi))?;

    let output_paths = page_output_paths(&output_path, pages.len());

    for (index, (path, png_bytes)) in output_paths.iter().zip(pages).enumerate() {
        if let Err(err) = std::fs::write(path, png_bytes) {
            for written_path in &output_paths[..index] {
                let _ = std::fs::remove_file(written_path);
            }
            return Err(err.to_string());
        }
    }

    Ok(output_paths)
}

/// Renders every page of a document to PNG bytes at the given pixel density.
///
/// `ppi` defaults to 144 (matching `typst-cli`'s default) when not given.
fn render_document_to_pngs(
    document: &PagedDocument,
    ppi: Option<f64>,
) -> Result<Vec<Vec<u8>>, String> {
    let options = build_render_options(ppi);

    document
        .pages()
        .iter()
        .map(|page| {
            typst_render::render(page, &options)
                .encode_png()
                .map_err(|err| format!("Failed to encode PNG: {err}"))
        })
        .collect()
}

fn build_render_options(ppi: Option<f64>) -> RenderOptions {
    let ppi = ppi.unwrap_or(144.0);

    RenderOptions {
        pixel_per_pt: typst::utils::Scalar::new(ppi / 72.0),
        render_bleed: false,
    }
}

/// Derives one output path per page. A single-page document is written
/// directly to `output_path`; multi-page documents get the 1-based page
/// number inserted before the file extension (e.g. `out.png` -> `out-1.png`,
/// `out-2.png`, ...).
fn page_output_paths(output_path: &str, page_count: usize) -> Vec<String> {
    if page_count <= 1 {
        return vec![output_path.to_string()];
    }

    let path = std::path::Path::new(output_path);
    let extension = path.extension().and_then(|ext| ext.to_str());
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(output_path);
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());

    (1..=page_count)
        .map(|page_number| {
            let file_name = match extension {
                Some(extension) => format!("{stem}-{page_number}.{extension}"),
                None => format!("{stem}-{page_number}"),
            };

            match parent {
                Some(parent) => parent.join(file_name).to_string_lossy().into_owned(),
                None => file_name,
            }
        })
        .collect()
}

fn build_pdf_options(
    pdf_standard: Option<&str>,
    pdf_tagged: Option<bool>,
) -> Result<PdfOptions, String> {
    let mut options = PdfOptions::default();

    if let Some(tagged) = pdf_tagged {
        options.tagged = tagged;
    }

    if let Some(standard_value) = pdf_standard {
        let standard = parse_pdf_standard(standard_value).ok_or_else(|| {
            format!(
                "Unsupported PDF standard '{}' . Supported values: {}",
                standard_value,
                SUPPORTED_PDF_STANDARDS.join(", ")
            )
        })?;

        if !options.tagged {
            if let Some(name) = tagging_required_by(&standard) {
                return Err(format!(
                    "cannot disable PDF tags because they are required by {name}"
                ));
            }
        }

        options.standards = PdfStandards::new(&[standard])
            .map_err(|err| format!("Invalid PDF standard: {err:?}"))?;
    }

    Ok(options)
}

fn tagging_required_by(standard: &PdfStandard) -> Option<&'static str> {
    match standard {
        PdfStandard::A_1a => Some("PDF/A-1a"),
        PdfStandard::A_2a => Some("PDF/A-2a"),
        PdfStandard::A_3a => Some("PDF/A-3a"),
        PdfStandard::Ua_1 => Some("PDF/UA-1"),
        _ => None,
    }
}

const SUPPORTED_PDF_STANDARDS: [&str; 17] = [
    "1.4", "1.5", "1.6", "1.7", "2.0", "a-1a", "a-1b", "a-2a", "a-2b", "a-2u", "a-3a", "a-3b",
    "a-3u", "a-4", "a-4e", "a-4f", "ua-1",
];

fn parse_pdf_standard(input: &str) -> Option<PdfStandard> {
    match input.trim().to_ascii_lowercase().as_str() {
        "1.4" => Some(PdfStandard::V_1_4),
        "1.5" => Some(PdfStandard::V_1_5),
        "1.6" => Some(PdfStandard::V_1_6),
        "1.7" => Some(PdfStandard::V_1_7),
        "2.0" => Some(PdfStandard::V_2_0),
        "a-1a" => Some(PdfStandard::A_1a),
        "a-1b" => Some(PdfStandard::A_1b),
        "a-2a" => Some(PdfStandard::A_2a),
        "a-2b" => Some(PdfStandard::A_2b),
        "a-2u" => Some(PdfStandard::A_2u),
        "a-3a" => Some(PdfStandard::A_3a),
        "a-3b" => Some(PdfStandard::A_3b),
        "a-3u" => Some(PdfStandard::A_3u),
        "a-4" => Some(PdfStandard::A_4),
        "a-4e" => Some(PdfStandard::A_4e),
        "a-4f" => Some(PdfStandard::A_4f),
        "ua-1" => Some(PdfStandard::Ua_1),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `build_pdf_options` only ever calls `PdfStandards::new` with a single
    /// standard, so it can never hit the conflicting-standards error branch.
    /// This exercises that branch directly against the underlying crate to
    /// confirm `PdfStandards::new`'s error type is still `Debug`-formattable
    /// (the `{err:?}` in `build_pdf_options` relies on this after typst-pdf
    /// 0.15 dropped `Display` from `HintedString`).
    #[test]
    fn conflicting_pdf_standards_error_is_debug_formattable() {
        let result = PdfStandards::new(&[PdfStandard::V_1_4, PdfStandard::V_1_7]);
        let err = result.expect_err("conflicting PDF version standards should fail to construct");
        let message = format!("Invalid PDF standard: {err:?}");
        assert!(!message.is_empty());
    }

    fn tar_with(files: &[(&str, &str)]) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        for (name, contents) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(contents.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder
                .append_data(&mut header, name, contents.as_bytes())
                .unwrap();
        }
        builder.into_inner().unwrap()
    }

    fn scratch_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("imprintor-test-{name}-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn empty_package_dir_is_not_treated_as_cached() {
        let root = scratch_dir("empty-cache");
        let path = root.join("preview/pkg/0.1.0");
        std::fs::create_dir_all(&path).unwrap();
        assert!(!is_unpacked_package(&path));

        let archive = tar_with(&[("typst.toml", "[package]"), ("lib.typ", "#let x = 1")]);
        install_package_archive(&archive, &path).unwrap();

        assert!(is_unpacked_package(&path));
        assert!(path.join("lib.typ").is_file());
        let leftovers: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".partial"))
            .collect();
        assert!(leftovers.is_empty(), "staging dir was not cleaned up");
        _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn archive_without_manifest_is_rejected_and_leaves_no_cache_entry() {
        let root = scratch_dir("no-manifest");
        let path = root.join("preview/pkg/0.1.0");

        let archive = tar_with(&[("lib.typ", "#let x = 1")]);
        let result = install_package_archive(&archive, &path);

        assert!(matches!(result, Err(PackageError::MalformedArchive(_))));
        assert!(!path.exists());
        _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn untagged_rejected_for_standards_that_require_tags() {
        for (input, name) in [
            ("a-1a", "PDF/A-1a"),
            ("a-2a", "PDF/A-2a"),
            ("a-3a", "PDF/A-3a"),
            ("ua-1", "PDF/UA-1"),
        ] {
            let err = build_pdf_options(Some(input), Some(false))
                .err()
                .unwrap_or_else(|| panic!("{input} should reject untagged output"));
            assert_eq!(
                err,
                format!("cannot disable PDF tags because they are required by {name}")
            );
        }
    }

    #[test]
    fn untagged_allowed_for_standards_without_tag_requirement() {
        for input in ["1.7", "2.0", "a-1b", "a-2b", "a-2u", "a-3b", "a-3u", "a-4"] {
            let options = build_pdf_options(Some(input), Some(false))
                .unwrap_or_else(|err| panic!("{input} should allow untagged output: {err}"));
            assert!(!options.tagged);
        }
        assert!(!build_pdf_options(None, Some(false)).unwrap().tagged);
    }

    #[test]
    fn extra_fonts_follow_the_base_fonts_and_do_not_leak_into_other_compiles() {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test/fonts").to_string();
        let with_extra = CompileFonts::new(&[directory]);
        let without = CompileFonts::new(&[]);

        let index = with_extra
            .book()
            .select_family("varela round")
            .last()
            .unwrap();
        assert_eq!(index, without.loaded.len());
        assert_eq!(
            with_extra.font(index).unwrap().info().family,
            "Varela Round"
        );
        assert!(with_extra.font(index + 1).is_none());

        assert!(without.font(index).is_none());
        assert!(without.book().info(index).is_none());
    }

    #[test]
    fn every_font_index_matches_the_book() {
        let fonts = CompileFonts::new(&[]);
        let embedded = fonts
            .book()
            .select_family("libertinus serif")
            .last()
            .unwrap();
        assert_eq!(
            fonts.font(embedded).unwrap().info(),
            fonts.book().info(embedded).unwrap()
        );
    }

    #[test]
    fn lone_compile_clears_everything() {
        let mut evictions = Evictions::default();
        let start = evictions.start();
        assert_eq!(evictions.finish(start), 0);
    }

    #[test]
    fn keeps_everything_used_since_the_oldest_running_compile_started() {
        let mut evictions = Evictions::default();
        let long = evictions.start();
        for n in 1..=50 {
            let short = evictions.start();
            assert_eq!(evictions.finish(short), n);
        }
        assert_eq!(evictions.finish(long), 0);
    }

    #[test]
    fn oldest_moves_to_the_next_running_compile() {
        let mut evictions = Evictions::default();
        let first = evictions.start(); // generation 0
        let filler = evictions.start();
        assert_eq!(evictions.finish(filler), 1);
        let second = evictions.start(); // generation 1
        let also_second = evictions.start(); // generation 1
                                             // `first` finishing is eviction 2, and `second` started after 1.
        assert_eq!(evictions.finish(first), 1);
        assert_eq!(evictions.finish(second), 2);
        assert_eq!(evictions.finish(also_second), 0);
    }
}

rustler::init!("Elixir.Imprintor");
