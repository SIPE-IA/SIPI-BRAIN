use clap::{Parser, Subcommand};
use sipibrain_migrate::import::ImportOptions;
use sipibrain_migrate::{
    DATABASE_URL_ENV, execute_import, execute_preflight, execute_verify, write_report_file,
};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(
    name = "sipibrain-migrate",
    about = "Isolated SQLite-to-PostgreSQL migration tool (reads target DSN exclusively from SIPIBRAIN_DATABASE_URL)"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Read-only preflight validation of SQLite snapshot and dedicated PostgreSQL target.
    Preflight {
        #[arg(long)]
        source: PathBuf,
        #[arg(long)]
        report: PathBuf,
    },
    /// Atomic single-transaction import of a validated SQLite snapshot into PostgreSQL.
    Import {
        #[arg(long)]
        source: PathBuf,
        #[arg(long)]
        report: PathBuf,
        #[arg(long)]
        manifest: Option<PathBuf>,
    },
    /// Read-only verification of transfer identity, row counts, keys, typed hashes, and relationships.
    Verify {
        #[arg(long)]
        source: PathBuf,
        #[arg(long)]
        report: PathBuf,
        #[arg(long)]
        manifest: Option<PathBuf>,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let dsn = std::env::var(DATABASE_URL_ENV).unwrap_or_default();

    let (report_path, ok, report) = match cli.command {
        Commands::Preflight { source, report } => {
            let (ok, rep) = execute_preflight(&source, &dsn).await;
            (report, ok, rep)
        }
        Commands::Import {
            source,
            report,
            manifest,
        } => {
            let (ok, rep) = execute_import(
                &source,
                &dsn,
                manifest.as_deref(),
                ImportOptions::default(),
            )
            .await;
            (report, ok, rep)
        }
        Commands::Verify {
            source,
            report,
            manifest,
        } => {
            let (ok, rep) = execute_verify(&source, &dsn, manifest.as_deref()).await;
            (report, ok, rep)
        }
    };

    if let Err(err) = write_report_file(&report_path, &report) {
        eprintln!("Failed writing migration report: {err}");
        return ExitCode::from(1);
    }

    if let Ok(summary) = serde_json::to_string(&report) {
        if ok {
            println!("{summary}");
        } else {
            eprintln!("{summary}");
        }
    }

    if ok {
        ExitCode::SUCCESS
    } else if report.error_code.as_deref() == Some("missing_database_url")
        || report.error_code.as_deref() == Some("invalid_database_url")
    {
        ExitCode::from(2)
    } else {
        ExitCode::from(1)
    }
}
