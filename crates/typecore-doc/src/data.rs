//! The data files a document reads.
//!
//! Every module's data references are read from its source (`typecore_author::data_sites`):
//! the handles it declares, the reads it makes with literal arguments, and the paths of every
//! `data(…)` call. Before the document is evaluated, each file those paths name is read once with
//! its encoding ([`DataCache::store`]), from the build before where its content is unchanged,
//! and the evaluation's data reads are answered from what was read ([`DataHost`]). The
//! diagnostics of the references, the files and their uses ([`DataReport`]) are made from
//! the same sites and the same reads, so the values a document shows and what the check reports
//! of them come from one reading of each file.
//!
//! Bound: one read file per path and encoding the document's modules name; a file no module
//! names any more is let go at the next build.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Value as Json, json};
use typecore_author::{
    Arg, DataCall, DataHandle, DataMethod, DataSites, Receiver, RowCall, RowMethod, data_sites,
    position, resolve_import,
};
use typecore_data::{
    CellOptions, Data, DataError, DataLimits, Header, Problem, REF, Read, Reference, RowRead,
    Target, is_data_path, kind, parse_reference, read, written_sheet,
};
use typecore_model::assets::{AssetError, AssetId, DocumentFiles};
use typecore_registry::diagnostic::nearest;
use typecore_registry::product::ProductComponents;
use typecore_registry::{Applicability, Code, Diagnostic, Fix, FixKind, Source, SourceEdit};
use typecore_script::Host;

use crate::is_module;

/// A file a document reads, with the encoding it is read in.
pub type DataKey = (String, Option<String>);

/// A data file as a build read it.
#[derive(Debug)]
pub enum Loaded {
    Read(Data),
    Missing,
    Failed(DataError),
}

/// The data files one evaluation reads, each read once.
#[derive(Debug, Default)]
pub struct DataStore {
    files: BTreeMap<DataKey, Arc<Loaded>>,
}

impl DataStore {
    fn get(&self, path: &str, encoding: Option<&str>) -> Option<&Loaded> {
        self.files
            .get(&(path.to_string(), encoding.map(str::to_string)))
            .map(Arc::as_ref)
    }

    fn data(&self, path: &str, encoding: Option<&str>) -> Option<&Data> {
        match self.get(path, encoding)? {
            Loaded::Read(d) => Some(d),
            _ => None,
        }
    }
}

/// The files read by the builds before, kept by path, encoding and content; a copy shares the
/// files read.
#[derive(Clone, Default)]
pub struct DataCache {
    kept: BTreeMap<DataKey, (Option<AssetId>, Arc<Loaded>)>,
    /// Files read and parsed so far.
    pub reads: u64,
}

impl DataCache {
    /// The files `wanted` names as `files` holds them now: a file whose content is the one read
    /// before is taken from then, and a file no longer wanted is let go.
    pub fn store(
        &mut self,
        files: &dyn DocumentFiles,
        wanted: &BTreeSet<DataKey>,
    ) -> Arc<DataStore> {
        self.kept.retain(|key, _| wanted.contains(key));
        let mut store = DataStore::default();
        for key in wanted {
            let id = files.id(&key.0).ok();
            if let Some((kept_id, loaded)) = self.kept.get(key)
                && *kept_id == id
            {
                store.files.insert(key.clone(), Arc::clone(loaded));
                continue;
            }
            let loaded = Arc::new(match id {
                None => Loaded::Missing,
                Some(_) => {
                    self.reads += 1;
                    match files.read(&key.0) {
                        Ok(bytes) => {
                            match read(&key.0, &bytes, key.1.as_deref(), &DataLimits::default()) {
                                Ok(data) => Loaded::Read(data),
                                Err(e) => Loaded::Failed(e),
                            }
                        }
                        Err(AssetError::Unknown(_)) => Loaded::Missing,
                        Err(e) => Loaded::Failed(DataError::Format {
                            message: e.to_string(),
                            expected: Vec::new(),
                        }),
                    }
                }
            });
            self.kept.insert(key.clone(), (id, Arc::clone(&loaded)));
            store.files.insert(key.clone(), loaded);
        }
        Arc::new(store)
    }
}

/// The data references of every module of `files`, by path, as the product's `components`
/// read them; a module with none is left out.
pub fn module_sites(
    files: &dyn DocumentFiles,
    components: &ProductComponents,
) -> BTreeMap<String, Arc<DataSites>> {
    files
        .paths()
        .filter(|p| is_module(p))
        .filter_map(|path| {
            let bytes = files.read(path).ok()?;
            let text = std::str::from_utf8(&bytes).ok()?;
            let sites = data_sites(path, text, components);
            (!sites.is_empty()).then(|| (path.to_string(), Arc::new(sites)))
        })
        .collect()
}

/// The files the modules' data references name, with their encodings.
pub fn wanted(sites: &BTreeMap<String, Arc<DataSites>>) -> BTreeSet<DataKey> {
    sites
        .values()
        .flat_map(|s| s.paths.iter().cloned())
        .collect()
}

/// The modules whose evaluation reads one of `paths`: those with a `data(…)` call naming it.
pub fn readers(
    sites: &BTreeMap<String, Arc<DataSites>>,
    paths: &BTreeSet<String>,
) -> BTreeSet<String> {
    sites
        .iter()
        .filter(|(_, s)| s.paths.iter().any(|(p, _)| paths.contains(p)))
        .map(|(m, _)| m.clone())
        .collect()
}

/// The data references of a document's modules and the data files they name, each read once.
pub struct DataInputs {
    sites: BTreeMap<String, Arc<DataSites>>,
    store: Arc<DataStore>,
}

impl DataInputs {
    /// The data references of `files`' modules, as the product's `components` read them, and
    /// the files they name, read.
    pub fn of(files: &dyn DocumentFiles, components: &ProductComponents) -> Self {
        let sites = module_sites(files, components);
        let store = DataCache::default().store(files, &wanted(&sites));
        DataInputs { sites, store }
    }

    /// The files the references name, as read.
    pub fn store(&self) -> &Arc<DataStore> {
        &self.store
    }

    /// What the references read and found.
    pub fn report(&self, files: &dyn DocumentFiles) -> DataReport {
        report(&self.sites, &self.store, files)
    }
}

/// What the data references of `files`' modules read and found, as the product's `components`
/// read them: the files with their status and sheets, every read with its value, and the
/// diagnostics a build reports of them. It answers whether or not the document builds.
pub fn data_report(files: &dyn DocumentFiles, components: &ProductComponents) -> DataReport {
    DataInputs::of(files, components).report(files)
}

/// The evaluation's data reads, answered from the files of one [`DataStore`].
pub struct DataHost(pub Arc<DataStore>);

fn text(v: &Json, key: &str) -> Option<String> {
    v.get(key).and_then(Json::as_str).map(str::to_string)
}

impl Host for DataHost {
    fn call(&self, request: &str) -> String {
        let answer = |value: Json| json!({ "value": value }).to_string();
        let Ok(r) = serde_json::from_str::<Json>(request) else {
            return json!({ "error": "data(): a request the host cannot read" }).to_string();
        };
        let (Some(op), Some(path)) = (text(&r, "op"), text(&r, "path")) else {
            return json!({ "error": "data(): a request names no read and no file" }).to_string();
        };
        let encoding = text(&r, "encoding");
        let Some(loaded) = self.0.get(&path, encoding.as_deref()) else {
            return json!({ "error": format!(
                "data({path:?}): the build reads the files a top-level const names by a literal path, and this one is not among them"
            ) })
            .to_string();
        };
        let data = match loaded {
            Loaded::Read(d) => Some(d),
            _ => None,
        };
        let format = text(&r, "format");
        let value = match op.as_str() {
            "cell" => data.map_or(Json::from(REF), |d| {
                d.cell(
                    &text(&r, "reference").unwrap_or_default(),
                    CellOptions {
                        format: format.as_deref(),
                        divide: r.get("divide").and_then(Json::as_f64),
                    },
                )
                .value
                .to_json()
            }),
            "table" => data.map_or_else(
                || json!({ "categories": [], "series": [] }),
                |d| {
                    let header = text(&r, "header")
                        .and_then(|h| Header::parse(&h))
                        .unwrap_or_default();
                    d.table(&text(&r, "range").unwrap_or_default(), header)
                        .value
                        .to_json()
                },
            ),
            "rows" => data.map_or(Json::Array(Vec::new()), |d| {
                Json::Array(
                    d.rows(
                        &text(&r, "range").unwrap_or_default(),
                        text(&r, "key").as_deref(),
                    )
                    .value
                    .iter()
                    .map(|row| row.key.to_json())
                    .collect(),
                )
            }),
            "text" | "value" => data.map_or(Json::from(REF), |d| {
                let read = if op == "text" {
                    RowRead::Text(format.as_deref())
                } else {
                    RowRead::Value
                };
                d.row_cell(
                    &text(&r, "range").unwrap_or_default(),
                    r.get("index").and_then(Json::as_u64).unwrap_or(0) as usize,
                    &text(&r, "column").unwrap_or_default(),
                    read,
                )
                .value
                .to_json()
            }),
            other => {
                return json!({ "error": format!("data(): {other} is not a read") }).to_string();
            }
        };
        answer(value)
    }
}

/// How a data file read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum DataStatus {
    Read,
    Missing,
    Unreadable { message: String },
}

/// One data file a document reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct DataFile {
    pub path: String,
    /// `csv`, `tsv`, `xlsx` or `json`; absent for an extension a document does not read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encoding: Option<String>,
    #[serde(flatten)]
    pub status: DataStatus,
    /// The sheets, in order (a CSV's one sheet is named after its file).
    pub sheets: Vec<String>,
    /// The names the workbook defines.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
}

/// One read a document makes of a data file, and the value it gave.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct DataUse {
    pub file: String,
    /// `cell`, `table` or `rows`, or a row's `text` or `value`.
    pub method: String,
    /// The reference or range as written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    /// Where it read: `실적!B3`, `'분기 실적'!A1:D5`, a JSON path; absent when it names nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// A row read's column and the row's index after the header row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[schemars(with = "serde_json::Value")]
    pub value: Json,
    /// Where the read is written.
    pub site: Source,
}

/// What a document's data references read and found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DataReport {
    pub diagnostics: Vec<Diagnostic>,
    pub files: Vec<DataFile>,
    pub uses: Vec<DataUse>,
}

/// The encodings a CSV that does not decode is tried in, for the fixes that name one.
const ENCODINGS: &[&str] = &[
    "euc-kr",
    "shift_jis",
    "gb18030",
    "big5",
    "utf-16le",
    "utf-16be",
    "windows-1252",
];

/// How many names a diagnostic offers.
const NEAREST: usize = 3;

/// The modules' texts, read once each.
struct Texts<'f> {
    files: &'f dyn DocumentFiles,
    texts: BTreeMap<String, String>,
}

impl Texts<'_> {
    fn text(&mut self, module: &str) -> &str {
        let files = self.files;
        self.texts.entry(module.to_string()).or_insert_with(|| {
            files
                .read(module)
                .ok()
                .and_then(|b| String::from_utf8(b.to_vec()).ok())
                .unwrap_or_default()
        })
    }

    fn source(&mut self, module: &str, range: &Range<usize>) -> Source {
        let text = self.text(module);
        let (line, column) = position(text, range.start);
        let (end_line, end_column) = position(text, range.end);
        Source {
            file: module.to_string(),
            line,
            column,
            end_line,
            end_column,
        }
    }

    fn edit(&mut self, module: &str, range: &Range<usize>, text: String) -> SourceEdit {
        let at = self.source(module, range);
        SourceEdit {
            file: at.file,
            line: at.line,
            column: at.column,
            end_line: at.end_line,
            end_column: at.end_column,
            text,
            create: false,
            delete: false,
        }
    }
}

/// A string as a quoted TSX literal.
fn quoted(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| format!("\"{s}\""))
}

/// A choice of replacements for a literal, one fix each.
fn choices(
    texts: &mut Texts<'_>,
    module: &str,
    at: &Arg<String>,
    choices: &[String],
    kind: FixKind,
    name: &str,
) -> Vec<Fix> {
    choices
        .iter()
        .map(|c| {
            Fix::new(
                kind,
                &[(name, c)],
                vec![texts.edit(module, &at.range, quoted(c))],
                Applicability::MaybeIncorrect,
            )
        })
        .collect()
}

/// A handle's reads joined across modules: each read with the module and handle it reads.
struct Joined<'s> {
    calls: Vec<(&'s str, &'s DataCall, &'s DataHandle)>,
    rows: Vec<(&'s str, &'s RowCall, &'s DataCall, &'s DataHandle)>,
}

fn join<'s>(sites: &'s BTreeMap<String, Arc<DataSites>>) -> Joined<'s> {
    let exists = |p: &str| sites.contains_key(p);
    let handle = |module: &'s str, receiver: &Receiver| -> Option<&'s DataHandle> {
        match receiver {
            Receiver::Local(name) => sites.get(module)?.handle(name),
            Receiver::Imported { specifier, name } => {
                let target = resolve_import(module, specifier, exists)?;
                let s = sites.get(&target)?;
                s.handle(s.exports.get(name)?)
            }
        }
    };
    let mut out = Joined {
        calls: Vec::new(),
        rows: Vec::new(),
    };
    for (module, s) in sites {
        for call in &s.calls {
            if let Some(h) = handle(module, &call.receiver) {
                out.calls.push((module, call, h));
            }
        }
        for row in &s.rows {
            if let Some(rows) = s.calls.iter().find(|c| c.call == row.rows)
                && let Some(h) = handle(module, &rows.receiver)
            {
                out.rows.push((module, row, rows, h));
            }
        }
    }
    out
}

/// The diagnostic of one problem a read found at `module`'s `call`.
fn problem_diagnostic(
    texts: &mut Texts<'_>,
    module: &str,
    file: &str,
    data: &Data,
    call: &DataCall,
    column: Option<&Arg<String>>,
    problem: &Problem,
) -> Diagnostic {
    let at_call = texts.source(module, &call_range(call));
    match problem {
        Problem::Reference {
            message,
            candidates,
        } => {
            let written = call.reference.as_ref();
            let reference = written.map(|r| r.value.as_str()).unwrap_or_default();
            // A sheet that is not there is offered by its nearest names with the rest of the
            // reference kept; a defined name is offered whole.
            let (looked, rest) = match parse_reference(reference) {
                Ok(r)
                    if r.sheet.is_some()
                        && !data
                            .sheet_names()
                            .iter()
                            .any(|s| Some(s) == r.sheet.as_ref()) =>
                {
                    let rest = reference[reference.rfind('!').map_or(0, |i| i + 1)..].to_string();
                    (r.sheet.unwrap_or_default(), Some(rest))
                }
                Ok(Reference {
                    target: Target::Name(n),
                    ..
                }) => (n, None),
                _ => (reference.to_string(), None),
            };
            let rewrite = |c: &str| match &rest {
                Some(rest) => format!("{}!{rest}", written_sheet(c)),
                None => c.to_string(),
            };
            let near = nearest(&looked, candidates.iter().map(String::as_str), NEAREST);
            let mut d = Diagnostic::new(Code::DataRefInvalid, format!("{file}: {message}"))
                .expected(near.clone())
                .at(Some(
                    written.map_or(at_call, |w| texts.source(module, &w.range)),
                ));
            d.actual = Some(reference.to_string());
            if let Some(w) = written
                && !matches!(data, Data::Json(_))
            {
                let fixed: Vec<String> = near.iter().map(|c| rewrite(c)).collect();
                d.fixes = choices(texts, module, w, &fixed, FixKind::READ_INSTEAD, "choice");
            }
            d
        }
        Problem::Column {
            column: name,
            header,
        } => {
            let near = nearest(name, header.iter().map(String::as_str), NEAREST);
            let literal = column.or(call.key.as_ref());
            let mut d = Diagnostic::new(
                Code::DataColumnMissing,
                format!("{file}: {}", problem.message()),
            )
            .expected(near.clone())
            .at(Some(
                literal.map_or(at_call, |l| texts.source(module, &l.range)),
            ));
            d.actual = Some(name.clone());
            if let Some(l) = literal {
                d.fixes = choices(texts, module, l, &near, FixKind::READ_COLUMN, "column");
            }
            d
        }
        Problem::Missing { .. } => Diagnostic::new(
            Code::DataValueMissing,
            format!("{file}: {}", problem.message()),
        )
        .at(Some(at_call)),
        Problem::Error { .. } => Diagnostic::new(
            Code::DataValueError,
            format!("{file}: {}", problem.message()),
        )
        .at(Some(at_call)),
        Problem::Type { .. } => {
            Diagnostic::new(Code::DataType, format!("{file}: {}", problem.message()))
                .at(Some(at_call))
        }
        Problem::Format { format, .. } => {
            let mut d =
                Diagnostic::new(Code::ValueInvalid, format!("{file}: {}", problem.message()))
                    .at(Some(at_call))
                    .prop("format");
            d.actual = Some(format.clone());
            d
        }
    }
}

fn call_range(call: &DataCall) -> Range<usize> {
    call.reference
        .as_ref()
        .map_or(call.call.clone(), |r| r.range.clone())
}

/// The diagnostic of a handle whose file is missing or does not read.
fn handle_diagnostic(
    texts: &mut Texts<'_>,
    files: &dyn DocumentFiles,
    module: &str,
    handle: &DataHandle,
    loaded: &Loaded,
) -> Option<Diagnostic> {
    let path = &handle.path.value;
    let at = texts.source(module, &handle.path.range);
    match loaded {
        Loaded::Read(_) => None,
        Loaded::Missing => {
            let candidates: Vec<&str> = files.paths().filter(|p| is_data_path(p)).collect();
            let near = nearest(path, candidates.iter().copied(), NEAREST);
            let mut d = Diagnostic::new(
                Code::DataMissing,
                format!("{path}: the document folder has no such data file"),
            )
            .expected(near.clone())
            .at(Some(at));
            d.actual = Some(path.clone());
            d.fixes = choices(
                texts,
                module,
                &handle.path,
                &near,
                FixKind::READ_INSTEAD,
                "choice",
            );
            Some(d)
        }
        Loaded::Failed(DataError::Encoding { message }) => {
            let bytes = files.read(path).ok()?;
            let decodes: Vec<String> = ENCODINGS
                .iter()
                .filter(|e| read(path, &bytes, Some(e), &DataLimits::default()).is_ok())
                .map(|e| e.to_string())
                .collect();
            let mut d = Diagnostic::new(Code::DataEncoding, format!("{path}: {message}"))
                .expected(decodes.clone())
                .at(Some(at));
            d.fixes = decodes
                .iter()
                .map(|e| {
                    let edit = match (&handle.encoding, &handle.options) {
                        (Some(written), _) => texts.edit(module, &written.range, quoted(e)),
                        (None, Some(options)) => texts.edit(
                            module,
                            &(options.start + 1..options.start + 1),
                            format!(" encoding: {},", quoted(e)),
                        ),
                        (None, None) => texts.edit(
                            module,
                            &(handle.path.range.end..handle.path.range.end),
                            format!(", {{ encoding: {} }}", quoted(e)),
                        ),
                    };
                    Fix::new(
                        FixKind::READ_AS_ENCODING,
                        &[("path", path), ("encoding", e)],
                        vec![edit],
                        Applicability::MaybeIncorrect,
                    )
                })
                .collect();
            Some(d)
        }
        Loaded::Failed(e) => {
            let expected = match e {
                DataError::Format { expected, .. } => expected.clone(),
                _ => Vec::new(),
            };
            Some(
                Diagnostic::new(Code::DataFormat, format!("{path}: {e}"))
                    .expected(expected)
                    .at(Some(at)),
            )
        }
    }
}

fn located(read: &Read<impl Sized>) -> Option<String> {
    read.at.as_ref().map(|a| a.text())
}

/// What the document's data references read and found, from the sites of its modules and the
/// files `store` read.
pub fn report(
    sites: &BTreeMap<String, Arc<DataSites>>,
    store: &DataStore,
    files: &dyn DocumentFiles,
) -> DataReport {
    let mut out = DataReport::default();
    if sites.values().all(|s| s.is_empty()) {
        return out;
    }
    let mut texts = Texts {
        files,
        texts: BTreeMap::new(),
    };
    for (key, loaded) in &store.files {
        let (status, sheets, names) = match loaded.as_ref() {
            Loaded::Read(d) => (DataStatus::Read, d.sheet_names(), d.defined_names()),
            Loaded::Missing => (DataStatus::Missing, Vec::new(), Vec::new()),
            Loaded::Failed(e) => (
                DataStatus::Unreadable {
                    message: e.to_string(),
                },
                Vec::new(),
                Vec::new(),
            ),
        };
        out.files.push(DataFile {
            path: key.0.clone(),
            kind: kind(&key.0).ok().map(|k| k.as_str().to_string()),
            encoding: key.1.clone(),
            status,
            sheets,
            names,
        });
    }
    for (module, s) in sites {
        for h in &s.handles {
            if let Some(loaded) =
                store.get(&h.path.value, h.encoding.as_ref().map(|e| e.value.as_str()))
                && let Some(d) = handle_diagnostic(&mut texts, files, module, h, loaded)
            {
                out.diagnostics.push(d);
            }
        }
    }
    let joined = join(sites);
    for (module, call, h) in &joined.calls {
        let encoding = h.encoding.as_ref().map(|e| e.value.as_str());
        let Some(data) = store.data(&h.path.value, encoding) else {
            continue;
        };
        let file = h.path.value.as_str();
        let reference = call
            .reference
            .as_ref()
            .map(|r| r.value.as_str())
            .unwrap_or_default();
        let (problems, value, at) = match call.method {
            DataMethod::Cell => {
                let read = data.cell(
                    reference,
                    CellOptions {
                        format: call.format.as_ref().map(|f| f.value.as_str()),
                        divide: call.divide,
                    },
                );
                let at = located(&read);
                (read.problems, read.value.to_json(), at)
            }
            DataMethod::Table => {
                let header = call
                    .header
                    .as_ref()
                    .and_then(|h| Header::parse(&h.value))
                    .unwrap_or_default();
                let read = data.table(reference, header);
                let at = located(&read);
                (read.problems, read.value.to_json(), at)
            }
            DataMethod::Rows => {
                let read = data.rows(reference, call.key.as_ref().map(|k| k.value.as_str()));
                let at = located(&read);
                let keys = read.value.iter().map(|r| r.key.to_json()).collect();
                (read.problems, Json::Array(keys), at)
            }
        };
        for p in &problems {
            out.diagnostics.push(problem_diagnostic(
                &mut texts, module, file, data, call, None, p,
            ));
        }
        let site = texts.source(module, &call.call);
        out.uses.push(DataUse {
            file: file.to_string(),
            method: call.method.as_str().to_string(),
            reference: call.reference.as_ref().map(|r| r.value.clone()),
            at,
            column: None,
            row: None,
            format: call.format.as_ref().map(|f| f.value.clone()),
            value,
            site,
        });
    }
    for (module, row, rows, h) in &joined.rows {
        let encoding = h.encoding.as_ref().map(|e| e.value.as_str());
        let Some(data) = store.data(&h.path.value, encoding) else {
            continue;
        };
        let file = h.path.value.as_str();
        let range = rows
            .reference
            .as_ref()
            .map(|r| r.value.as_str())
            .unwrap_or_default();
        let Some(column) = &row.column else {
            continue;
        };
        let count = data.rows(range, None).value.len();
        let read = match row.method {
            RowMethod::Text => RowRead::Text(row.format.as_ref().map(|f| f.value.as_str())),
            RowMethod::Value => RowRead::Value,
        };
        let site = texts.source(module, &row.call);
        // The row call's problems are reported at the row call.
        let at_row = DataCall {
            reference: Some(column.clone()),
            ..(*rows).clone()
        };
        let mut reported_column = false;
        for index in 0..count {
            let cell = data.row_cell(range, index, &column.value, read);
            for p in &cell.problems {
                if matches!(p, Problem::Column { .. }) {
                    if reported_column {
                        continue;
                    }
                    reported_column = true;
                }
                out.diagnostics.push(problem_diagnostic(
                    &mut texts,
                    module,
                    file,
                    data,
                    &at_row,
                    Some(column),
                    p,
                ));
            }
            out.uses.push(DataUse {
                file: file.to_string(),
                method: match row.method {
                    RowMethod::Text => "text",
                    RowMethod::Value => "value",
                }
                .to_string(),
                reference: Some(range.to_string()),
                at: located(&cell),
                column: Some(column.value.clone()),
                row: Some(index),
                format: row.format.as_ref().map(|f| f.value.clone()),
                value: cell.value.to_json(),
                site: site.clone(),
            });
        }
    }
    out
}
