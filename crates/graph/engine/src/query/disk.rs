//! A disposable local dataset. Only the source owns identities. An index is built
//! beside the previous snapshot and installed after the entire input is accepted.
use std::fs::File;
use std::io::{self, BufReader, Read, Seek};
use std::path::Path;

use oxrdf::{GraphName, Quad, Term};
pub use oxrdfio::RdfFormat;
use oxrdfio::RdfParser;
use redb::{
    Database, ReadOnlyTable, ReadableDatabase, ReadableTable, ReadableTableMetadata,
    TableDefinition,
};
use spareval::{InternalQuad, QueryableDataset};

use super::{Answering, CancellationToken, QueryError, QueryOptions, answer};

type Key = (u8, u64, u64, u64, u64);
const ORDERS: [[usize; 4]; 6] = [
    [0, 1, 2, 3],
    [1, 2, 0, 3],
    [2, 0, 1, 3],
    [3, 0, 1, 2],
    [3, 1, 2, 0],
    [3, 2, 0, 1],
];
const META: TableDefinition<u8, &[u8]> = TableDefinition::new("mere.source");
const IDS: TableDefinition<&str, u64> = TableDefinition::new("mere.ids");
const TEXT: TableDefinition<u64, &str> = TableDefinition::new("mere.text");
const ROWS: TableDefinition<Key, ()> = TableDefinition::new("mere.rows");
const GRAPHS: TableDefinition<u64, ()> = TableDefinition::new("mere.graphs");
const FORMAT: &[u8] = b"mere.disk-index/1\0";

/// Cache size bounds the database page cache, not SPARQL result collection.
/// Use the iterator from `query` to avoid collecting large answers.
pub struct DiskOptions {
    pub cache_bytes: usize,
    pub cancellation: Option<CancellationToken>,
}

impl Default for DiskOptions {
    fn default() -> Self {
        Self {
            cache_bytes: 32 * 1024 * 1024,
            cancellation: None,
        }
    }
}

impl DiskOptions {
    fn check(&self) -> io::Result<()> {
        if self
            .cancellation
            .as_ref()
            .is_some_and(CancellationToken::is_cancelled)
        {
            return Err(io::Error::other("disk index cancelled"));
        }
        Ok(())
    }
}

pub struct DiskIndex {
    ids: ReadOnlyTable<&'static str, u64>,
    text: ReadOnlyTable<u64, &'static str>,
    rows: ReadOnlyTable<Key, ()>,
    graphs: ReadOnlyTable<u64, ()>,
    statements: u64,
    rebuilt: bool,
}

impl DiskIndex {
    /// `cache` is a dedicated directory. On a hit the input is hashed, never parsed.
    /// Source, parser, base IRI and on-disk format must all agree.
    ///
    /// # Errors
    /// Returns errors reading the source or installing a replacement, including
    /// cancellation, parse errors and changes to the input during a build.
    pub fn open(
        source: &Path,
        cache: &Path,
        format: RdfFormat,
        base: Option<&str>,
        options: &DiskOptions,
    ) -> io::Result<Self> {
        options.check()?;
        std::fs::create_dir_all(cache)?;
        let path = cache.join("mere-index.redb");
        if path.exists() && source.canonicalize()? == path.canonicalize()? {
            return Err(io::Error::other("index path is the RDF source"));
        }
        let mut input = File::open(source)?;
        let mut hash = blake3::Hasher::new();
        hash.update(FORMAT);
        let contexts = crate::ContextCache::full();
        if matches!(format, RdfFormat::JsonLd { .. }) {
            hash.update(&contexts.revision().to_multihash_bytes());
        }
        hash.update(format!("{format:?}:{base:?}\0").as_bytes());
        let mut reader = Hashing {
            input: &mut input,
            hash: hash.clone(),
            options,
        };
        io::copy(&mut reader, &mut io::sink())?;
        let fingerprint = reader.hash.finalize();
        let mut builder = Database::builder();
        builder.set_cache_size(options.cache_bytes);
        if let Ok(index) = Self::read(&builder, &path, fingerprint.as_bytes(), false) {
            return Ok(index);
        }
        input.rewind()?;
        let temp = tempfile::Builder::new()
            .prefix("mere-build-")
            .tempfile_in(cache)?;
        let db = builder.create(temp.path()).map_err(io::Error::other)?;
        let mut reader = Hashing {
            input: &mut input,
            hash,
            options,
        };
        let mut parser = RdfParser::from_format(format);
        if let Some(base) = base {
            parser = parser.with_base_iri(base).map_err(io::Error::other)?;
        }
        let parsed = parser
            .for_reader(BufReader::new(&mut reader))
            .with_document_loader(move |iri| {
                let bytes = contexts
                    .get(iri)
                    .ok_or_else(|| format!("missing offline context: {iri}"))?;
                Ok(oxrdfio::LoadedDocument {
                    url: iri.to_owned(),
                    content: bytes.to_vec(),
                    format,
                })
            });
        build(&db, parsed, options)?;
        if reader.hash.finalize() != fingerprint {
            return Err(io::Error::other("source changed during indexing"));
        }
        let tx = db.begin_write().map_err(io::Error::other)?;
        tx.open_table(META)
            .map_err(io::Error::other)?
            .insert(0, fingerprint.as_bytes().as_slice())
            .map_err(io::Error::other)?;
        tx.commit().map_err(io::Error::other)?;
        drop(db);
        options.check()?;
        temp.persist(&path).map_err(|err| err.error)?;
        Self::read(&builder, &path, fingerprint.as_bytes(), true)
    }

    fn read(builder: &redb::Builder, path: &Path, key: &[u8], rebuilt: bool) -> io::Result<Self> {
        let db = builder.open_read_only(path).map_err(io::Error::other)?;
        let tx = db.begin_read().map_err(io::Error::other)?;
        let meta = tx.open_table(META).map_err(io::Error::other)?;
        if !meta
            .get(0)
            .map_err(io::Error::other)?
            .is_some_and(|v| v.value() == key)
        {
            return Err(io::Error::other("incompatible disk index"));
        }
        let rows = tx.open_table(ROWS).map_err(io::Error::other)?;
        let statements = rows.len().map_err(io::Error::other)? / ORDERS.len() as u64;
        Ok(Self {
            ids: tx.open_table(IDS).map_err(io::Error::other)?,
            text: tx.open_table(TEXT).map_err(io::Error::other)?,
            graphs: tx.open_table(GRAPHS).map_err(io::Error::other)?,
            rows,
            statements,
            rebuilt,
        })
    }

    pub fn rebuilt(&self) -> bool {
        self.rebuilt
    }
    pub fn statements(&self) -> u64 {
        self.statements
    }

    /// Query the snapshot without loading the dataset into memory.
    ///
    /// # Errors
    /// Returns query preparation and evaluation errors. Errors encountered
    /// during iteration are returned by the iterator itself.
    pub fn query(&self, query: &str, options: QueryOptions) -> Result<Answering<'_>, QueryError> {
        answer::start(self, query, options)
    }
}

struct Hashing<'a> {
    input: &'a mut File,
    hash: blake3::Hasher,
    options: &'a DiskOptions,
}

impl Read for Hashing<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.options.check()?;
        let n = self.input.read(buf)?;
        self.hash.update(&buf[..n]);
        Ok(n)
    }
}

fn build<E: std::error::Error + Send + Sync + 'static>(
    db: &Database,
    mut source: impl Iterator<Item = Result<Quad, E>>,
    options: &DiskOptions,
) -> io::Result<()> {
    let mut next = 0u64;
    loop {
        let mut tx = db.begin_write().map_err(io::Error::other)?;
        tx.set_durability(redb::Durability::None)
            .map_err(io::Error::other)?;
        let mut finished = false;
        {
            let mut ids = tx.open_table(IDS).map_err(io::Error::other)?;
            let mut text = tx.open_table(TEXT).map_err(io::Error::other)?;
            let mut rows = tx.open_table(ROWS).map_err(io::Error::other)?;
            let mut graphs = tx.open_table(GRAPHS).map_err(io::Error::other)?;
            let mut intern = |value: String| -> io::Result<u64> {
                if let Some(known) = ids.get(value.as_str()).map_err(io::Error::other)? {
                    return Ok(known.value());
                }
                next += 1;
                ids.insert(value.as_str(), next).map_err(io::Error::other)?;
                text.insert(next, value.as_str())
                    .map_err(io::Error::other)?;
                Ok(next)
            };
            for _ in 0..8192 {
                options.check()?;
                let Some(q) = source.next() else {
                    finished = true;
                    break;
                };
                let q = q.map_err(io::Error::other)?;
                let graph = match q.graph_name {
                    GraphName::DefaultGraph => 0,
                    g => {
                        let id = intern(g.to_string())?;
                        graphs.insert(id, ()).map_err(io::Error::other)?;
                        id
                    },
                };
                let row = [
                    intern(q.subject.to_string())?,
                    intern(q.predicate.to_string())?,
                    intern(q.object.to_string())?,
                    graph,
                ];
                for (i, order) in ORDERS.iter().enumerate() {
                    let [a, b, c, d] = order.map(|at| row[at]);
                    rows.insert((i as u8, a, b, c, d), ())
                        .map_err(io::Error::other)?;
                }
            }
        }
        tx.commit().map_err(io::Error::other)?;
        if finished {
            return Ok(());
        }
    }
}

impl DiskIndex {
    fn term(&self, id: u64) -> io::Result<Term> {
        self.text
            .get(id)
            .map_err(io::Error::other)?
            .ok_or_else(|| io::Error::other("missing dictionary entry"))?
            .value()
            .parse()
            .map_err(io::Error::other)
    }

    fn scan(
        &self,
        terms: [Option<&Term>; 4],
        graph: Option<Option<&Term>>,
    ) -> io::Result<Box<dyn Iterator<Item = io::Result<InternalQuad<Term>>> + '_>> {
        let mut bound = [None; 4];
        for (at, term) in terms.into_iter().enumerate() {
            if let Some(term) = term {
                let Some(id) = self
                    .ids
                    .get(term.to_string().as_str())
                    .map_err(io::Error::other)?
                else {
                    return Ok(Box::new(std::iter::empty()));
                };
                bound[at] = Some(id.value());
            }
        }
        let named = graph.is_none();
        if matches!(graph, Some(None)) {
            bound[3] = Some(0);
        }
        // All eight S/P/O binding masks are prefixes in one of the three
        // rotations. Select the graph-first variant only for a fixed graph.
        let start = if named { 0 } else { 3 };
        let at = (start..start + 3)
            .max_by_key(|&i| {
                ORDERS[i]
                    .iter()
                    .take_while(|&&k| bound[k].is_some())
                    .count()
            })
            .unwrap();
        let order = ORDERS[at];
        let key = |fill| {
            let [a, b, c, d] = order.map(|k| bound[k].unwrap_or(fill));
            (at as u8, a, b, c, d)
        };
        let found = self
            .rows
            .range(key(0)..=key(u64::MAX))
            .map_err(io::Error::other)?;
        Ok(Box::new(found.filter_map(move |entry| {
            let (key, _) = match entry {
                Ok(t) => t,
                Err(err) => return Some(Err(io::Error::other(err))),
            };
            let (_, a, b, c, d) = key.value();
            let mut row = [0; 4];
            for (at, value) in order.into_iter().zip([a, b, c, d]) {
                row[at] = value;
            }
            let [s, p, o, g] = row;
            if named && g == 0 {
                return None;
            }
            Some((|| {
                Ok(InternalQuad {
                    subject: self.term(s)?,
                    predicate: self.term(p)?,
                    object: self.term(o)?,
                    graph_name: (g != 0).then(|| self.term(g)).transpose()?,
                })
            })())
        })))
    }
}

impl<'a> QueryableDataset<'a> for &'a DiskIndex {
    type InternalTerm = Term;
    type Error = io::Error;

    fn internalize_term(&self, term: Term) -> io::Result<Term> {
        Ok(term)
    }
    fn externalize_term(&self, term: Term) -> io::Result<Term> {
        Ok(term)
    }

    fn internal_named_graphs(&self) -> impl Iterator<Item = io::Result<Term>> + use<'a> {
        let db = *self;
        let rows = db.graphs.range::<u64>(..);
        let iter: Box<dyn Iterator<Item = io::Result<Term>> + 'a> = match rows {
            Ok(rows) => {
                Box::new(rows.map(move |row| db.term(row.map_err(io::Error::other)?.0.value())))
            },
            Err(err) => Box::new(std::iter::once(Err(io::Error::other(err)))),
        };
        iter
    }

    fn internal_quads_for_pattern(
        &self,
        s: Option<&Term>,
        p: Option<&Term>,
        o: Option<&Term>,
        graph: Option<Option<&Term>>,
    ) -> impl Iterator<Item = io::Result<InternalQuad<Term>>> + use<'a> {
        self.scan([s, p, o, graph.flatten()], graph)
            .unwrap_or_else(|err| Box::new(std::iter::once(Err(err))))
    }
}
