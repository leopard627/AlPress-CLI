//! Local, expiring originals for explicit terminal compression. No telemetry.
use std::{
    env,
    fs::{self, File, OpenOptions},
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, Read, Seek, SeekFrom, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

const TTL: u64 = 86400;
const LEGACY: u64 = 32;
const HEADER: u64 = 40;
const LIMIT: u64 = 64 * 1024 * 1024;
const MAX_FILES: usize = 512;
fn number(buf: &[u8], n: usize) -> u64 {
    u64::from_le_bytes(buf[n * 8..n * 8 + 8].try_into().unwrap())
}
fn valid(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|c| c.is_ascii_hexdigit())
}
fn fail() -> io::Error {
    io::Error::other("Local history unavailable")
}
fn epoch() -> io::Result<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|v| v.as_secs())
        .map_err(|_| fail())
}

struct Entry {
    path: PathBuf,
    header: u64,
    events: u64,
    original: u64,
    delivered: u64,
    reread: u64,
    reads: u64,
}
struct Store {
    _guard: File,
    dir: PathBuf,
    scope: String,
    uid: u32,
    now: u64,
}
impl Store {
    fn open() -> io::Result<Self> {
        let cwd = env::current_dir()?;
        let mut hash = DefaultHasher::new();
        cwd.hash(&mut hash);
        let meta = cwd.metadata()?;
        (meta.dev(), meta.ino()).hash(&mut hash);
        let scope = format!("{:016x}", hash.finish());
        let home = PathBuf::from(env::var_os("HOME").ok_or_else(fail)?);
        if !home.is_absolute() {
            return Err(fail());
        }
        let dir = home.join(".alpress-output-v1");
        match fs::DirBuilder::new().mode(0o700).create(&dir) {
            Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
            _ => {}
        }
        let st = fs::symlink_metadata(&dir)?;
        if !st.is_dir() || st.mode() & 0o077 != 0 || st.uid() != home.metadata()?.uid() {
            return Err(fail());
        }
        let guard = File::open(&dir)?;
        guard.lock()?;
        Ok(Self {
            _guard: guard,
            dir,
            scope,
            uid: st.uid(),
            now: epoch()?,
        })
    }
    fn path(&self, id: &str, version: u64) -> PathBuf {
        let suffix = if version == LEGACY { "out" } else { "out2" };
        self.dir.join(format!("{}-{id}.{suffix}", self.scope))
    }
    fn entry(&self, path: PathBuf, header: u64) -> io::Result<Option<Entry>> {
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        self.validate(&meta, header)?;
        let mut buf = [0u8; HEADER as usize];
        File::open(&path)?.read_exact(&mut buf[..header as usize])?;
        let created = number(&buf, 0);
        if self.now.saturating_sub(created) >= TTL || created > self.now {
            fs::remove_file(path)?;
            return Ok(None);
        }
        Ok(Some(Entry {
            path,
            header,
            original: meta.len() - header,
            delivered: number(&buf, 1),
            reread: number(&buf, 2),
            reads: number(&buf, 3),
            events: if header == LEGACY { 1 } else { number(&buf, 4) },
        }))
    }
    fn find(&self, id: &str) -> io::Result<Option<Entry>> {
        for header in [HEADER, LEGACY] {
            if let Some(e) = self.entry(self.path(id, header), header)? {
                return Ok(Some(e));
            }
        }
        Ok(None)
    }
    // Only new content and inventory commands need to enumerate global storage.
    // A replay or repeated emission is a direct lookup, even at the quota.
    fn validate(&self, meta: &fs::Metadata, header: u64) -> io::Result<()> {
        if !meta.is_file()
            || meta.nlink() != 1
            || meta.uid() != self.uid
            || meta.mode() & 0o077 != 0
            || meta.len() <= header
            || meta.len() > header + super::MAX_BYTES as u64
        {
            return Err(fail());
        }
        Ok(())
    }
    fn inventory(&self, capacity_only: bool) -> io::Result<(Vec<Entry>, u64, usize)> {
        let (mut live, mut used, mut files) = (Vec::new(), 0, 0);
        for item in fs::read_dir(&self.dir)? {
            let item = item?;
            let name = item.file_name();
            let Some((stem, ext)) = name.to_str().and_then(|n| n.rsplit_once('.')) else {
                continue;
            };
            let header = match ext {
                "out" => LEGACY,
                "out2" => HEADER,
                _ => continue,
            };
            let Some((project, id)) = stem.split_once('-') else {
                continue;
            };
            if !valid(project) || !valid(id) {
                continue;
            }
            if capacity_only {
                // Fresh snapshots count in full against both limits. Avoid
                // opening each file just to learn its length. Replay, accounting
                // and clear always check the actual timestamp in the header.
                let meta = item.metadata()?;
                self.validate(&meta, header)?;
                if let Some(created) = meta
                    .created()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    && created.as_secs() <= self.now
                    && self.now - created.as_secs() < TTL - 60
                {
                    used += meta.len();
                    files += 1;
                    continue;
                }
            }
            if let Some(e) = self.entry(item.path(), header)? {
                used += e.original + e.header;
                files += 1;
                if project == self.scope {
                    live.push(e)
                }
            }
        }
        Ok((live, used, files))
    }
}

impl Entry {
    fn load(&self) -> io::Result<(File, Vec<u8>)> {
        let mut f = OpenOptions::new().read(true).write(true).open(&self.path)?;
        f.seek(SeekFrom::Start(self.header))?;
        let mut raw = vec![0; self.original as usize];
        f.read_exact(&mut raw)?;
        Ok((f, raw))
    }
}

pub fn save(data: &[u8], body: &str) -> io::Result<Option<String>> {
    let store = Store::open()?;
    // This is a scoped index, never an access credential. Always check the
    // bytes before accepting a hit, even on a digest collision.
    let mut hash = DefaultHasher::new();
    store.scope.hash(&mut hash);
    data.hash(&mut hash);
    // Fixed-width decimal packs cleanly into numeric tokens. Keep the same
    // full 64-bit identity and the existing hex index on disk.
    let digest = hash.finish();
    let id = format!("{digest:016x}");
    let shown = format!("[alpress original {digest:020}]\n{body}");
    if shown.len() >= data.len() {
        return Ok(None);
    }
    if let Some(entry) = store.find(&id)? {
        if entry.header != HEADER || entry.original != data.len() as u64 {
            return Ok(None);
        }
        let (mut file, original) = entry.load()?;
        if original != data {
            return Ok(None);
        }
        file.seek(SeekFrom::Start(8))?;
        let fields = [
            entry.delivered.saturating_add(shown.len() as u64),
            entry.reread,
            entry.reads,
            entry.events.saturating_add(1),
        ];
        file.write_all(&fields.map(u64::to_le_bytes).concat())?;
        return Ok(Some(shown));
    }
    let (_, used, files) = store.inventory(true)?;
    if used + data.len() as u64 + HEADER > LIMIT || files >= MAX_FILES {
        return Ok(None);
    }
    let path = store.path(&id, HEADER);
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    let result = (|| {
        let fields = [store.now, shown.len() as u64, 0, 0, 1];
        f.write_all(&fields.map(u64::to_le_bytes).concat())?;
        f.write_all(data)?;
        f.flush()
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(path);
        return Err(e);
    }
    Ok(Some(shown))
}

pub enum View<'a> {
    Full,
    Range(usize, usize),
    Find(&'a str),
}

// Merge overlapping windows. Send raw lines only once per read, with their
// original one-based positions. No regex, subprocess or external inference.
fn matching(raw: &[u8], term: &str) -> io::Result<Vec<u8>> {
    let source = std::str::from_utf8(raw).map_err(|_| fail())?;
    let lines = source.split_inclusive('\n').collect::<Vec<_>>();
    let mut sent = 0;
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if !line.contains(term) {
            continue;
        }
        let start = i.saturating_sub(1).max(sent);
        sent = (i + 2).min(lines.len());
        for (j, row) in lines[start..sent].iter().enumerate() {
            write!(&mut out, "{}:{}", start + j + 1, row)?;
        }
    }
    Ok(out)
}

pub fn original(id: &str, view: View) -> io::Result<()> {
    let index;
    let id = if id.len() == 20 && id.bytes().all(|b| b.is_ascii_digit()) {
        index = format!("{:016x}", id.parse::<u64>().map_err(|_| fail())?);
        index.as_str()
    } else {
        id
    };
    if !valid(id) {
        return Err(fail());
    }
    let store = Store::open()?;
    let e = store.find(id)?.ok_or_else(fail)?;
    let (mut f, raw) = e.load()?;
    let data = match view {
        View::Full => raw,
        View::Range(start, end) => {
            let lines: Vec<_> = raw.split_inclusive(|b| *b == b'\n').collect();
            if start == 0 || end < start || end > lines.len() {
                return Err(io::Error::other("Use one-based inclusive line numbers"));
            }
            lines[start - 1..end].concat()
        }
        View::Find(term) => matching(&raw, term)?,
    };
    f.seek(SeekFrom::Start(16))?;
    f.write_all(&e.reread.saturating_add(data.len() as u64).to_le_bytes())?;
    f.write_all(&e.reads.saturating_add(1).to_le_bytes())?;
    drop(store);
    io::stdout().write_all(&data)
}
pub fn savings(json: bool) -> io::Result<()> {
    let store = Store::open()?;
    let (mut before, mut after, mut reread, mut reads) = (0u128, 0u128, 0u128, 0u128);
    let (live, _, _) = store.inventory(false)?;
    let mut count = 0u128;
    for e in &live {
        count += e.events as u128;
        before += e.original as u128 * e.events as u128;
        after += e.delivered as u128;
        reread += e.reread as u128;
        reads += e.reads as u128;
    }
    let unique = live.len();
    let net = before.div_ceil(4) as i128 - after.div_ceil(4) as i128 - reread.div_ceil(4) as i128;
    if json {
        println!(
            r#"{{"compressed":{count},"uniqueOriginals":{unique},"originalBytes":{before},"deliveredBytes":{after},"rereadBytes":{reread},"reads":{reads},"estimatedNetTokens":{net}}}"#
        )
    } else {
        println!(
            "AlPress · local · 24 h · {count} compressed outputs · {unique} originals\n{before} B → {after} B · {reread} B restored ({reads} reads)\nEstimated net savings {net:+} tokens (4 bytes/token)"
        )
    }
    Ok(())
}
pub fn clear() -> io::Result<()> {
    let store = Store::open()?;
    for e in store.inventory(false)?.0 {
        fs::remove_file(&e.path)?;
    }
    Ok(())
}
