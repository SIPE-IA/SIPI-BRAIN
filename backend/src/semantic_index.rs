use crate::{
    db,
    models::{ApiError, ErrorCode},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
    sync::Mutex,
};

pub const SEMANTIC_DIMENSION: usize = 384;
pub const DEFAULT_PROFILE_ID: &str = "e5-small-v1";
pub const DEFAULT_MODEL_NAME: &str = "intfloat/multilingual-e5-small";
pub const DEFAULT_MODEL_REVISION: &str = "local-deterministic-v1";
pub const DEFAULT_SEGMENTER_VERSION: &str = "e5-token-v1";
pub const MODEL_DIR_VAR: &str = "SIPIBRAIN_SEMANTIC_MODEL_DIR";
pub const ONNX_PROFILE_ID: &str = "e5-small-onnx-v1";
pub const ONNX_MODEL_REVISION: &str = "614241f622f53c4eeff9890bdc4f31cfecc418b3";
/// SHA-256 of `model.onnx`; the worker refuses to load any other file.
pub const ONNX_MODEL_DIGEST: &str =
    "ca456c06b3a9505ddfd9131408916dd79290368331e7d76bb621f1cba6bc8665";
pub const DEFAULT_MAX_TOKENS: usize = 256;
pub const PINNED_WORKER_DIGEST: &str =
    "f53521c1760bb33bcb820311ad30f7c5cebb28b707579bd899901a51f7feb2b8";
pub const DEFAULT_MODEL_DIGEST: &str = PINNED_WORKER_DIGEST;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticProfile {
    pub profile_id: String,
    pub model_name: String,
    pub model_revision: String,
    pub model_digest: String,
    pub dimension: i32,
    pub segmenter_version: String,
    pub max_tokens: i32,
}

impl SemanticProfile {
    /// The real local model when a model directory is set; otherwise the deterministic encoder.
    /// Each has its own profile so their vectors are never compared with each other.
    pub fn for_model_dir(model_dir: Option<&str>) -> Self {
        if model_dir.is_none_or(|dir| dir.trim().is_empty()) {
            return Self::default_candidate();
        }
        Self {
            profile_id: ONNX_PROFILE_ID.to_owned(),
            model_revision: ONNX_MODEL_REVISION.to_owned(),
            model_digest: ONNX_MODEL_DIGEST.to_owned(),
            ..Self::default_candidate()
        }
    }

    pub fn configured() -> Self {
        Self::for_model_dir(std::env::var(MODEL_DIR_VAR).ok().as_deref())
    }

    pub fn default_candidate() -> Self {
        Self {
            profile_id: DEFAULT_PROFILE_ID.to_owned(),
            model_name: DEFAULT_MODEL_NAME.to_owned(),
            model_revision: DEFAULT_MODEL_REVISION.to_owned(),
            model_digest: PINNED_WORKER_DIGEST.to_owned(),
            dimension: SEMANTIC_DIMENSION as i32,
            segmenter_version: DEFAULT_SEGMENTER_VERSION.to_owned(),
            max_tokens: DEFAULT_MAX_TOKENS as i32,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmbedKind {
    Query,
    Passage,
}

impl EmbedKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Query => "query",
            Self::Passage => "passage",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmbedError {
    pub code: &'static str,
}

impl EmbedError {
    pub fn new(code: &'static str) -> Self {
        Self { code }
    }
}

pub type EmbedFuture<'a> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<Vec<Vec<f32>>, EmbedError>> + Send + 'a>>;

pub trait SemanticEmbedder: Send + Sync {
    fn embed<'a>(&'a self, kind: EmbedKind, texts: &'a [String]) -> EmbedFuture<'a>;
    fn max_tokens(&self) -> usize {
        DEFAULT_MAX_TOKENS
    }
}

/// Deterministic token-level segmentation without exceeding `max_tokens`.
/// Uses stable whitespace/alphanumeric token boundaries with overlap=16 tokens
/// so long wiki entries are deterministically chunked while queries can be validated strictly.
pub fn count_tokens(text: &str) -> usize {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|tok| !tok.is_empty())
        .count()
}

pub fn segment_passage(title: &str, body_markdown: &str, max_tokens: usize) -> Vec<String> {
    let limit = max_tokens.clamp(8, 512);
    let combined = format!("{}\n{}", title.trim(), body_markdown.trim());
    let words: Vec<&str> = combined.split_whitespace().collect();
    if words.is_empty() {
        return vec![format!("passage: {}", title.trim())];
    }

    let mut chunks = Vec::new();
    let mut start = 0usize;
    let overlap = (limit / 8).min(16);

    while start < words.len() {
        let mut end = start;
        let mut token_count = 0usize;
        while end < words.len() {
            let word_tokens = count_tokens(words[end]).max(1);
            if end > start && token_count + word_tokens > limit {
                break;
            }
            token_count += word_tokens;
            end += 1;
        }
        if end == start {
            end += 1;
        }
        chunks.push(format!("passage: {}", words[start..end].join(" ")));
        if end >= words.len() {
            break;
        }
        let step_back = overlap.min(end - start - 1);
        start = end - step_back;
    }

    chunks
}

/// Validates every embedding is finite, has exact 384 dimensions, and non-zero L2 norm for cosine distance.
pub fn validate_vector(vec: &[f32]) -> Result<(), EmbedError> {
    if vec.len() != SEMANTIC_DIMENSION {
        return Err(EmbedError::new("invalid_vector_dimension"));
    }
    let mut sum_sq = 0.0_f64;
    for &x in vec {
        if !x.is_finite() {
            return Err(EmbedError::new("non_finite_vector"));
        }
        sum_sq += f64::from(x) * f64::from(x);
    }
    if !sum_sq.is_finite() || sum_sq <= 1e-12 {
        return Err(EmbedError::new("zero_vector"));
    }
    Ok(())
}

pub fn format_pgvector_literal(vec: &[f32]) -> Result<String, EmbedError> {
    validate_vector(vec)?;
    let mut out = String::with_capacity(vec.len() * 11 + 2);
    out.push('[');
    for (idx, val) in vec.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        use std::fmt::Write;
        let _ = write!(&mut out, "{val:.7}");
    }
    out.push(']');
    Ok(out)
}

/// Verifies the pinned SHA-256 digest of the local inference worker script (LF-normalized).
pub fn verify_worker_script_digest(script_path: &Path, expected_digest: &str) -> Result<(), EmbedError> {
    let bytes = std::fs::read(script_path).map_err(|_| EmbedError::new("worker_script_missing"))?;
    let mut normalized = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
            i += 1;
            continue;
        }
        normalized.push(bytes[i]);
        i += 1;
    }
    let actual = format!("{:x}", Sha256::digest(&normalized));
    if actual != expected_digest {
        return Err(EmbedError::new("worker_digest_mismatch"));
    }
    Ok(())
}

struct WorkerProcess {
    _child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

/// Persistent private local inference worker shared across web and stdio requests.
/// Spawns once on demand, verifies its pinned SHA-256 digest before launch,
/// and never performs network calls or runtime downloads.
pub struct LocalInferenceWorker {
    script_path: PathBuf,
    expected_digest: String,
    max_tokens: usize,
    process: Mutex<Option<WorkerProcess>>,
}

impl LocalInferenceWorker {
    pub fn pinned(script_path: PathBuf, expected_digest: String) -> Self {
        Self {
            script_path,
            expected_digest,
            max_tokens: DEFAULT_MAX_TOKENS,
            process: Mutex::new(None),
        }
    }

    pub fn from_repo_root() -> Self {
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../scripts/semantic-inference/server.py");
        Self::pinned(script, PINNED_WORKER_DIGEST.to_owned())
    }

    async fn ensure_process<'a>(
        &self,
        slot: &'a mut Option<WorkerProcess>,
    ) -> Result<&'a mut WorkerProcess, EmbedError> {
        if slot.is_some() {
            return Ok(slot.as_mut().unwrap());
        }
        verify_worker_script_digest(&self.script_path, &self.expected_digest)?;
        let python_bin = std::env::var("SIPIBRAIN_PYTHON")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "python".to_owned());
        let mut child = Command::new(&python_bin)
            .arg("-I")
            .arg("-B")
            .arg(&self.script_path)
            .env("HF_HUB_OFFLINE", "1")
            .env("TRANSFORMERS_OFFLINE", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|_| EmbedError::new("inference_spawn_failed"))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| EmbedError::new("inference_pipe_failed"))?;
        let stdout = BufReader::new(
            child
                .stdout
                .take()
                .ok_or_else(|| EmbedError::new("inference_pipe_failed"))?,
        );
        *slot = Some(WorkerProcess {
            _child: child,
            stdin,
            stdout,
        });
        Ok(slot.as_mut().unwrap())
    }
}

#[derive(Deserialize)]
struct WorkerResponse {
    ok: bool,
    vectors: Option<Vec<Vec<f32>>>,
    code: Option<String>,
}

impl SemanticEmbedder for LocalInferenceWorker {
    fn max_tokens(&self) -> usize {
        self.max_tokens
    }

    fn embed<'a>(&'a self, kind: EmbedKind, texts: &'a [String]) -> EmbedFuture<'a> {
        Box::pin(async move {
            if texts.is_empty() {
                return Err(EmbedError::new("invalid_input"));
            }
            let payload = serde_json::json!({
                "op": "embed",
                "kind": kind.as_str(),
                "texts": texts,
            });
            let mut line = serde_json::to_string(&payload)
                .map_err(|_| EmbedError::new("serialization_failed"))?;
            line.push('\n');

            let mut guard = self.process.lock().await;
            // A new process loads the model before it answers, which takes far longer than a reply.
            let wait = Duration::from_secs(if guard.is_none() { 120 } else { 10 });
            let worker = self.ensure_process(&mut guard).await?;
            let io_res = tokio::time::timeout(wait, async {
                worker.stdin.write_all(line.as_bytes()).await?;
                worker.stdin.flush().await?;
                let mut reply = String::new();
                let n = worker.stdout.read_line(&mut reply).await?;
                if n == 0 {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::UnexpectedEof,
                        "worker exited",
                    ));
                }
                Ok(reply)
            })
            .await;

            let reply = match io_res {
                Ok(Ok(r)) => r,
                _ => {
                    *guard = None;
                    return Err(EmbedError::new("inference_unavailable"));
                }
            };

            let parsed: WorkerResponse =
                serde_json::from_str(&reply).map_err(|_| EmbedError::new("inference_bad_reply"))?;
            if !parsed.ok {
                let code = match parsed.code.as_deref() {
                    Some("query_exceeds_token_limit") => "query_exceeds_token_limit",
                    Some("invalid_input") => "invalid_input",
                    _ => "inference_failed",
                };
                return Err(EmbedError::new(code));
            }
            let vectors = parsed
                .vectors
                .ok_or_else(|| EmbedError::new("inference_bad_reply"))?;
            if vectors.len() != texts.len() {
                return Err(EmbedError::new("inference_count_mismatch"));
            }
            for vec in &vectors {
                validate_vector(vec)?;
            }
            Ok(vectors)
        })
    }
}

pub async fn ensure_profile(pool: &PgPool, profile: &SemanticProfile) -> Result<(), ApiError> {
    let profile = profile.clone();
    db::write(pool, move |conn| {
        let profile = profile.clone();
        Box::pin(async move {
            sqlx::query(
                "INSERT INTO semantic_profiles
                    (profile_id, model_name, model_revision, model_digest, dimension, segmenter_version, max_tokens, created_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                 ON CONFLICT (profile_id) DO NOTHING",
            )
            .bind(&profile.profile_id)
            .bind(&profile.model_name)
            .bind(&profile.model_revision)
            .bind(&profile.model_digest)
            .bind(profile.dimension)
            .bind(&profile.segmenter_version)
            .bind(profile.max_tokens)
            .bind(db::now())
            .execute(&mut *conn)
            .await?;

            // Verify immutability of profile definition: changing digest/revision requires a new profile_id.
            let stored: (String, String, i32, String, i32) = sqlx::query_as(
                "SELECT model_revision, model_digest, dimension, segmenter_version, max_tokens
                 FROM semantic_profiles
                 WHERE profile_id = $1",
            )
            .bind(&profile.profile_id)
            .fetch_one(&mut *conn)
            .await?;
            if stored
                != (
                    profile.model_revision,
                    profile.model_digest,
                    profile.dimension,
                    profile.segmenter_version,
                    profile.max_tokens,
                )
            {
                return Err(ApiError(ErrorCode::ConflictChanged));
            }
            Ok(())
        })
    })
    .await
}

/// Durably enqueues a semantic indexing job inside the SAME business write transaction
/// for all registered profiles, without performing any inference inside the lock.
pub async fn enqueue_revision_jobs_on(
    conn: &mut PgConnection,
    record_id: &str,
    revision_id: &str,
) -> Result<(), ApiError> {
    let now = db::now();
    // Cancel any obsolete pending/failed jobs for older revisions of the same record.
    sqlx::query(
        "UPDATE semantic_index_jobs
         SET state = 'cancelled', lease_expires_at = NULL, updated_at = $1
         WHERE record_id = $2
           AND revision_id <> $3
           AND state IN ('pending', 'failed')",
    )
    .bind(&now)
    .bind(record_id)
    .bind(revision_id)
    .execute(&mut *conn)
    .await?;

    // Enqueue for every configured profile idempotently (unique by revision_id + profile_id).
    sqlx::query(
        "INSERT INTO semantic_index_jobs
            (record_id, revision_id, profile_id, state, attempts, next_attempt_at, lease_expires_at, error_code, updated_at)
         SELECT $1, $2, p.profile_id, 'pending', 0, 0, NULL, NULL, $3
         FROM semantic_profiles p
         ON CONFLICT (revision_id, profile_id) DO NOTHING",
    )
    .bind(record_id)
    .bind(revision_id)
    .bind(&now)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Idempotently reconciles missing indexing jobs for all active records in PostgreSQL
/// (e.g., after migrating from SQLite or registering a new profile).
pub async fn reconcile_missing_jobs(pool: &PgPool, profile_id: &str) -> Result<u64, ApiError> {
    let profile_id = profile_id.to_owned();
    db::write(pool, move |conn| {
        let profile_id = profile_id.clone();
        Box::pin(async move {
            let now = db::now();
            // Cancel obsolete jobs whose revision is no longer the active head.
            sqlx::query(
                "UPDATE semantic_index_jobs j
                 SET state = 'cancelled', lease_expires_at = NULL, updated_at = $1
                 FROM records r
                 WHERE r.id = j.record_id
                   AND j.profile_id = $2
                   AND j.state IN ('pending', 'failed')
                   AND (r.state <> 'active' OR r.head_revision_id <> j.revision_id)",
            )
            .bind(&now)
            .bind(&profile_id)
            .execute(&mut *conn)
            .await?;

            let inserted = sqlx::query(
                "INSERT INTO semantic_index_jobs
                    (record_id, revision_id, profile_id, state, attempts, next_attempt_at, lease_expires_at, error_code, updated_at)
                 SELECT r.id, r.head_revision_id, $1, 'pending', 0, 0, NULL, NULL, $2
                 FROM records r
                 WHERE r.state = 'active'
                 ON CONFLICT (revision_id, profile_id) DO NOTHING",
            )
            .bind(&profile_id)
            .bind(&now)
            .execute(&mut *conn)
            .await?;
            Ok(inserted.rows_affected())
        })
    })
    .await
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimedJob {
    pub record_id: String,
    pub revision_id: String,
    pub profile_id: String,
    pub title: String,
    pub body_markdown: String,
    pub max_tokens: usize,
    pub attempts: i32,
}

/// Claims the next eligible pending, retryable failed, or expired-lease running job.
/// Never runs inference inside the lock.
pub async fn claim_next_job(
    pool: &PgPool,
    profile_id: &str,
    now_unix: i64,
    lease_seconds: i64,
) -> Result<Option<ClaimedJob>, ApiError> {
    let profile_id = profile_id.to_owned();
    db::write(pool, move |conn| {
        let profile_id = profile_id.clone();
        Box::pin(async move {
            let now_iso = db::now();
            // First cancel any non-running jobs whose record is no longer active or whose revision is stale.
            sqlx::query(
                "UPDATE semantic_index_jobs j
                 SET state = 'cancelled', lease_expires_at = NULL, updated_at = $1
                 FROM records r
                 WHERE r.id = j.record_id
                   AND j.profile_id = $2
                   AND j.state IN ('pending', 'failed')
                   AND (r.state <> 'active' OR r.head_revision_id <> j.revision_id)",
            )
            .bind(&now_iso)
            .bind(&profile_id)
            .execute(&mut *conn)
            .await?;

            let candidate: Option<(String, String, String, String, i32, i32)> = sqlx::query_as(
                "SELECT j.record_id, j.revision_id, r.title, v.body_markdown, p.max_tokens, j.attempts
                 FROM semantic_index_jobs j
                 JOIN records r ON r.id = j.record_id
                 JOIN revisions v ON v.id = j.revision_id AND v.record_id = j.record_id
                 JOIN semantic_profiles p ON p.profile_id = j.profile_id
                 WHERE j.profile_id = $1
                   AND r.state = 'active'
                   AND r.head_revision_id = j.revision_id
                   AND (
                       (j.state = 'pending' AND j.next_attempt_at <= $2)
                       OR (j.state = 'failed' AND j.next_attempt_at <= $2)
                       OR (j.state = 'running' AND j.lease_expires_at IS NOT NULL AND j.lease_expires_at <= $2)
                   )
                 ORDER BY j.next_attempt_at ASC, j.record_id COLLATE \"C\" ASC
                 LIMIT 1",
            )
            .bind(&profile_id)
            .bind(now_unix)
            .fetch_optional(&mut *conn)
            .await?;

            let Some((record_id, revision_id, title, body_markdown, max_tokens, attempts)) =
                candidate
            else {
                return Ok(None);
            };

            let lease_until = now_unix + lease_seconds.max(1);
            sqlx::query(
                "UPDATE semantic_index_jobs
                 SET state = 'running',
                     attempts = attempts + 1,
                     lease_expires_at = $1,
                     error_code = NULL,
                     updated_at = $2
                 WHERE revision_id = $3 AND profile_id = $4",
            )
            .bind(lease_until)
            .bind(&now_iso)
            .bind(&revision_id)
            .bind(&profile_id)
            .execute(&mut *conn)
            .await?;

            Ok(Some(ClaimedJob {
                record_id,
                revision_id,
                profile_id,
                title,
                body_markdown,
                max_tokens: max_tokens.max(1) as usize,
                attempts: attempts + 1,
            }))
        })
    })
    .await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobOutcome {
    Published { chunks: usize },
    CancelledStale,
    Failed { code: &'static str },
}

/// Executes inference outside any DB lock, then publishes a complete vector set ONLY if
/// the revision is still the current active head (protecting against late publication).
pub async fn complete_claimed_job(
    pool: &PgPool,
    embedder: &dyn SemanticEmbedder,
    job: &ClaimedJob,
    now_unix: i64,
    retry_backoff_seconds: i64,
) -> Result<JobOutcome, ApiError> {
    // Only record title + revision body_markdown are ever embedded — NEVER original_sources.body!
    let chunks = segment_passage(&job.title, &job.body_markdown, job.max_tokens);
    let embed_result = embedder.embed(EmbedKind::Passage, &chunks).await;

    let vectors = match embed_result {
        Ok(vecs) => {
            let mut formatted = Vec::with_capacity(vecs.len());
            let mut invalid_code: Option<&'static str> = None;
            for v in &vecs {
                match format_pgvector_literal(v) {
                    Ok(lit) => formatted.push(lit),
                    Err(e) => {
                        invalid_code = Some(e.code);
                        break;
                    }
                }
            }
            if let Some(code) = invalid_code {
                mark_job_failed(pool, job, code, now_unix, retry_backoff_seconds).await?;
                return Ok(JobOutcome::Failed { code });
            }
            formatted
        }
        Err(e) => {
            mark_job_failed(pool, job, e.code, now_unix, retry_backoff_seconds).await?;
            return Ok(JobOutcome::Failed { code: e.code });
        }
    };

    let record_id = job.record_id.clone();
    let revision_id = job.revision_id.clone();
    let profile_id = job.profile_id.clone();
    let chunk_count = vectors.len();

    db::write(pool, move |conn| {
        let (record_id, revision_id, profile_id, vectors) = (
            record_id.clone(),
            revision_id.clone(),
            profile_id.clone(),
            vectors.clone(),
        );
        Box::pin(async move {
            let now_iso = db::now();
            // Re-verify eligibility & current head right before publication (late-job guard).
            let still_current: bool = sqlx::query_scalar(
                "SELECT EXISTS(
                    SELECT 1 FROM records
                    WHERE id = $1 AND head_revision_id = $2 AND state = 'active'
                )",
            )
            .bind(&record_id)
            .bind(&revision_id)
            .fetch_one(&mut *conn)
            .await?;

            if !still_current {
                sqlx::query(
                    "UPDATE semantic_index_jobs
                     SET state = 'cancelled', lease_expires_at = NULL, error_code = NULL, updated_at = $1
                     WHERE revision_id = $2 AND profile_id = $3",
                )
                .bind(&now_iso)
                .bind(&revision_id)
                .bind(&profile_id)
                .execute(&mut *conn)
                .await?;
                return Ok(JobOutcome::CancelledStale);
            }

            // Atomically publish complete vector set for (revision_id, profile_id) and prune stale revisions.
            sqlx::query(
                "DELETE FROM semantic_embeddings
                 WHERE record_id = $1 AND profile_id = $2",
            )
            .bind(&record_id)
            .bind(&profile_id)
            .execute(&mut *conn)
            .await?;

            for (idx, literal) in vectors.iter().enumerate() {
                sqlx::query(
                    "INSERT INTO semantic_embeddings (record_id, revision_id, profile_id, chunk_index, embedding)
                     VALUES ($1, $2, $3, $4, $5::vector)",
                )
                .bind(&record_id)
                .bind(&revision_id)
                .bind(&profile_id)
                .bind(idx as i32)
                .bind(literal)
                .execute(&mut *conn)
                .await?;
            }

            sqlx::query(
                "UPDATE semantic_index_jobs
                 SET state = 'ready', lease_expires_at = NULL, error_code = NULL, updated_at = $1
                 WHERE revision_id = $2 AND profile_id = $3",
            )
            .bind(&now_iso)
            .bind(&revision_id)
            .bind(&profile_id)
            .execute(&mut *conn)
            .await?;

            Ok(JobOutcome::Published {
                chunks: chunk_count,
            })
        })
    })
    .await
}

async fn mark_job_failed(
    pool: &PgPool,
    job: &ClaimedJob,
    code: &'static str,
    now_unix: i64,
    retry_backoff_seconds: i64,
) -> Result<(), ApiError> {
    let revision_id = job.revision_id.clone();
    let profile_id = job.profile_id.clone();
    let next_at = now_unix + retry_backoff_seconds.max(0);
    db::write(pool, move |conn| {
        let (revision_id, profile_id) = (revision_id.clone(), profile_id.clone());
        Box::pin(async move {
            sqlx::query(
                "UPDATE semantic_index_jobs
                 SET state = 'failed',
                     next_attempt_at = $1,
                     lease_expires_at = NULL,
                     error_code = $2,
                     updated_at = $3
                 WHERE revision_id = $4 AND profile_id = $5",
            )
            .bind(next_at)
            .bind(code)
            .bind(db::now())
            .bind(&revision_id)
            .bind(&profile_id)
            .execute(&mut *conn)
            .await?;
            Ok(())
        })
    })
    .await
}

/// Convenience driver that reconciles missing jobs and processes all currently due jobs.
pub async fn index_all_pending(
    pool: &PgPool,
    embedder: &dyn SemanticEmbedder,
    profile_id: &str,
    now_unix: i64,
) -> Result<usize, ApiError> {
    reconcile_missing_jobs(pool, profile_id).await?;
    let mut processed = 0usize;
    while let Some(job) = claim_next_job(pool, profile_id, now_unix, 60).await? {
        complete_claimed_job(pool, embedder, &job, now_unix, 60).await?;
        processed += 1;
    }
    Ok(processed)
}

/// Indexes new and changed records in the background; a failure is retried on the next round.
pub async fn run(pool: PgPool) {
    let profile = SemanticProfile::configured();
    let embedder = default_embedder();
    loop {
        let round = async {
            ensure_profile(&pool, &profile).await?;
            let now = time::OffsetDateTime::now_utc().unix_timestamp();
            index_all_pending(&pool, embedder.as_ref(), &profile.profile_id, now).await
        };
        if let Err(error) = round.await {
            eprintln!("Semantic indexing failed: {:?}", error.0);
        }
        tokio::time::sleep(Duration::from_secs(10)).await;
    }
}

/// Returns how many active eligible records are missing ready embeddings for `profile_id`.
pub async fn uncovered_eligible_count(pool: &PgPool, profile_id: &str) -> Result<i64, ApiError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*)
         FROM records r
         WHERE r.state = 'active'
           AND (
               NOT EXISTS (
                   SELECT 1 FROM semantic_index_jobs j
                   WHERE j.record_id = r.id
                     AND j.revision_id = r.head_revision_id
                     AND j.profile_id = $1
                     AND j.state = 'ready'
               )
               OR NOT EXISTS (
                   SELECT 1 FROM semantic_embeddings e
                   WHERE e.record_id = r.id
                     AND e.revision_id = r.head_revision_id
                     AND e.profile_id = $1
               )
           )",
    )
    .bind(profile_id)
    .fetch_one(pool)
    .await?;
    Ok(count)
}

pub fn default_embedder() -> Arc<dyn SemanticEmbedder> {
    Arc::new(LocalInferenceWorker::from_repo_root())
}
