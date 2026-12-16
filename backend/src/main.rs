use clap::{Parser, Subcommand};
use sipibrain::{api, auth, config, db, pilot, semantic_index, semantic_ops, services};
use std::{
    io::{self, Write},
    net::SocketAddr,
    path::PathBuf,
    process::ExitCode,
};

#[derive(Parser)]
#[command(
    name = "sipibrain",
    version,
    about = "Local synthetic SIPI-brain pilot backed by PostgreSQL 18 + pgvector. Never use real sensitive data."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Seed fictitious pilot knowledge only; never creates usable user credentials.
    SeedPilot {
        #[arg(long, required = true)]
        synthetic: bool,
    },
    /// Initialize the PostgreSQL schema and session store (requires pgvector 0.8.x).
    InitDb,
    /// Interactively create the first administrator (only once).
    BootstrapAdmin,
    /// Create a programmer; password is prompted, never accepted as an argument.
    CreateUser {
        #[arg(long)]
        username: String,
    },
    /// Designate an active user as company permission manager.
    DesignateCompanyManager {
        #[arg(long)]
        username: String,
        #[arg(long)]
        designation_ref: String,
    },
    /// Choose the wiki that receives the contributions Nexus captures for a company.
    SetReceivingCompartment {
        #[arg(long)]
        wiki_id: String,
        #[arg(long)]
        company_id: String,
    },
    /// Designate an active user as global publication approver.
    DesignateGlobalApprover {
        #[arg(long)]
        username: String,
        #[arg(long)]
        designation_ref: String,
    },
    /// Serve one local memory request over private process pipes.
    MemoryLocalStdio {
        #[arg(long)]
        principal: String,
    },
    /// Private operator commands for semantic index inspection and failed-job retries.
    SemanticIndex {
        #[command(subcommand)]
        action: SemanticIndexAction,
    },
    /// Serve API and compiled Vue bundle on loopback only.
    Serve {
        #[arg(long, default_value = "127.0.0.1:8080")]
        bind: SocketAddr,
        #[arg(long, default_value = "frontend/dist")]
        static_dir: PathBuf,
    },
}

#[derive(Subcommand)]
enum SemanticIndexAction {
    /// List eligible records not yet ready in the given wiki and profile (read-only).
    Status {
        #[arg(long)]
        wiki_id: String,
        #[arg(long)]
        profile_id: String,
        #[arg(long)]
        operator: Option<String>,
    },
    /// Turn on semantic search, record links and hybrid retrieval, after the evaluation passed.
    Activate {
        #[arg(long)]
        operator: String,
        #[arg(long)]
        web_verified: bool,
        #[arg(long)]
        agent_verified: bool,
    },
    /// Turn semantic search off for both channels.
    Deactivate {
        #[arg(long)]
        operator: String,
    },
    /// Requeue a failed job for the current active revision of a record.
    Retry {
        #[arg(long)]
        record_id: String,
        #[arg(long, default_value = semantic_index::DEFAULT_PROFILE_ID)]
        profile_id: String,
        #[arg(long)]
        revision_id: Option<String>,
        #[arg(long)]
        operator: Option<String>,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    match run(Cli::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<(), String> {
    if matches!(cli.command, Command::SeedPilot { synthetic: false }) {
        return Err("Synthetic seeding requires --synthetic.".into());
    }
    if let Command::Serve {
        bind,
        ref static_dir,
    } = cli.command
    {
        config::validate_bind(bind)?;
        if !static_dir.is_dir() || !static_dir.join("index.html").is_file() {
            return Err("Static directory must contain index.html.".into());
        }
    }

    let dsn = config::database_url()?;
    let pool = match cli.command {
        Command::InitDb => db::init_db(&dsn).await?,
        _ => db::open_runtime(&dsn).await?,
    };

    match cli.command {
        Command::InitDb => println!("Database initialized."),
        Command::MemoryLocalStdio { principal } => {
            sipibrain::local_memory_stdio::serve_once(pool.clone(), principal).await?;
        }
        Command::SeedPilot { .. } => {
            pilot::seed(&pool).await.map_err(
                |_| "Synthetic seed failed; existing contributions were not overwritten.",
            )?;
            println!("Synthetic pilot ready. User assignments remain administrator-managed.");
            println!(
                "Wikis: {} (SIPI Insight), {} (SIPI Estimador)",
                pilot::INSIGHT,
                pilot::ESTIMADOR
            );
            println!("Projects: {} (Alfa), {} (Beta)", pilot::ALFA, pilot::BETA);
            println!("Clients: pilot-client-alfa, pilot-client-beta");
        }
        Command::BootstrapAdmin | Command::CreateUser { .. } => {
            let admin = matches!(cli.command, Command::BootstrapAdmin);
            let username = match cli.command {
                Command::CreateUser { username } => username,
                _ => {
                    print!("Administrator username: ");
                    io::stdout().flush().map_err(|_| "Cannot prompt.")?;
                    let mut name = String::new();
                    io::stdin()
                        .read_line(&mut name)
                        .map_err(|_| "Cannot read username.")?;
                    name.trim().to_owned()
                }
            };
            let password = rpassword::prompt_password("Password: ")
                .map_err(|_| "Cannot read password from terminal.")?;
            let confirmation = rpassword::prompt_password("Confirm password: ")
                .map_err(|_| "Cannot read password from terminal.")?;
            if password != confirmation {
                return Err("Passwords do not match.".into());
            }
            auth::create_user(&pool, &username, password, admin)
                .await
                .map_err(|_| "User creation rejected; check username and administrator state.")?;
            println!("User created.");
        }
        Command::DesignateCompanyManager {
            username,
            designation_ref,
        } => {
            let user_id: Option<String> = sqlx::query_scalar(
                "SELECT id FROM users WHERE username = $1 AND active = true",
            )
            .bind(&username)
            .fetch_optional(&pool)
            .await
            .map_err(|_| "Database query failed.")?;
            let user_id = user_id.ok_or("Active user not found.")?;
            services::designate_company_permission_manager(&pool, &user_id, &designation_ref)
                .await
                .map_err(|_| "Company manager designation rejected.")?;
            println!("Company permission manager designated.");
        }
        Command::SetReceivingCompartment {
            wiki_id,
            company_id,
        } => {
            services::set_receiving_compartment(&pool, &wiki_id, &company_id)
                .await
                .map_err(|_| "Compartment not found.")?;
            println!("Receiving compartment set.");
        }
        Command::DesignateGlobalApprover {
            username,
            designation_ref,
        } => {
            let user_id: Option<String> = sqlx::query_scalar(
                "SELECT id FROM users WHERE username = $1 AND active = true",
            )
            .bind(&username)
            .fetch_optional(&pool)
            .await
            .map_err(|_| "Database query failed.")?;
            let user_id = user_id.ok_or("Active user not found.")?;
            services::designate_global_publication_approver(&pool, &user_id, &designation_ref)
                .await
                .map_err(|_| "Global approver designation rejected.")?;
            println!("Global publication approver designated.");
        }
        Command::SemanticIndex { action } => match action {
            SemanticIndexAction::Activate {
                operator,
                web_verified,
                agent_verified,
            } => {
                let runtime = sipibrain::semantic_search::SemanticRuntime::default();
                let check = semantic_ops::set_semantic_activation(
                    &pool, &runtime, &operator, true, web_verified, agent_verified,
                )
                .await
                .map_err(|e| match e.0 {
                    sipibrain::models::ErrorCode::Forbidden => "Operator authorization required.",
                    sipibrain::models::ErrorCode::ConflictChanged => {
                        "Some records are not indexed yet; nothing was activated."
                    }
                    _ => "Both channels must be verified for the deployed profile; nothing was activated.",
                })?;
                match check {
                    sipibrain::semantic_search::ActivationCheck::Enabled { profile_id } => {
                        println!("Semantic search enabled with profile {profile_id}.");
                    }
                    sipibrain::semantic_search::ActivationCheck::Disabled(reason) => {
                        return Err(format!("Semantic search stays disabled: {reason}."));
                    }
                }
            }
            SemanticIndexAction::Deactivate { operator } => {
                let runtime = sipibrain::semantic_search::SemanticRuntime::default();
                semantic_ops::set_semantic_activation(&pool, &runtime, &operator, false, false, false)
                    .await
                    .map_err(|_| "Operator authorization required.")?;
                println!("Semantic search disabled.");
            }
            SemanticIndexAction::Status {
                wiki_id,
                profile_id,
                operator,
            } => {
                let op = operator
                    .or_else(|| std::env::var("SIPIBRAIN_OPERATOR").ok())
                    .unwrap_or_default();
                let report =
                    semantic_ops::semantic_index_status(&pool, &op, &wiki_id, &profile_id)
                        .await
                        .map_err(|e| match e.0 {
                            sipibrain::models::ErrorCode::Forbidden => {
                                "Operator authorization required.".to_owned()
                            }
                            sipibrain::models::ErrorCode::NotFound => {
                                "Wiki or semantic profile not found.".to_owned()
                            }
                            _ => "Semantic index status check failed.".to_owned(),
                        })?;
                let json = serde_json::to_string(&report)
                    .map_err(|_| "Failed serializing semantic index status.".to_owned())?;
                println!("{json}");
            }
            SemanticIndexAction::Retry {
                record_id,
                profile_id,
                revision_id,
                operator,
            } => {
                let op = operator
                    .or_else(|| std::env::var("SIPIBRAIN_OPERATOR").ok())
                    .unwrap_or_default();
                let res = semantic_ops::semantic_index_retry(
                    &pool,
                    &op,
                    &record_id,
                    &profile_id,
                    revision_id.as_deref(),
                )
                .await
                .map_err(|e| match e.0 {
                    sipibrain::models::ErrorCode::Forbidden => {
                        "Operator authorization required.".to_owned()
                    }
                    sipibrain::models::ErrorCode::NotFound => {
                        "Record or semantic profile not found.".to_owned()
                    }
                    sipibrain::models::ErrorCode::ConflictChanged => {
                        "Revision is obsolete or already ready; retry rejected.".to_owned()
                    }
                    _ => "Record is ineligible for semantic retry.".to_owned(),
                })?;
                let json = serde_json::to_string(&res)
                    .map_err(|_| "Failed serializing semantic index retry result.".to_owned())?;
                println!("{json}");
            }
        },
        Command::Serve { bind, static_dir } => {
            let listener = tokio::net::TcpListener::bind(bind)
                .await
                .map_err(|_| "Cannot open loopback listener.")?;
            let bound = listener
                .local_addr()
                .map_err(|_| "Cannot resolve listener address.")?;
            let origin = config::origin(bound)?;
            if std::env::var_os(semantic_index::MODEL_DIR_VAR).is_some() {
                tokio::spawn(semantic_index::run(pool.clone()));
            }
            if let Some(classifier) = sipibrain::sectors::Classifier::from_env() {
                tokio::spawn(sipibrain::sectors::run(pool.clone(), classifier));
            }
            if let Some(relator) = sipibrain::relations::relator_from_env() {
                tokio::spawn(sipibrain::relations::run(pool.clone(), relator));
            }
            let catalog = if let Some(path) = std::env::var_os("SIPIBRAIN_LOCAL_MTLS_CONFIG") {
                if bound.ip() != std::net::Ipv4Addr::LOCALHOST {
                    return Err("Local mTLS requires an IPv4 loopback listener.".into());
                }
                sipibrain::agent_connection::Catalog::local_mtls(&PathBuf::from(path))?
            } else {
                #[cfg(feature = "local-connection-fixture")]
                {
                    if let Some(path) = std::env::var_os("SIPIBRAIN_LOCAL_FIXTURE_CATALOG") {
                        let path = PathBuf::from(path);
                        if bound.ip() != std::net::Ipv4Addr::LOCALHOST
                            || !path.is_absolute()
                            || path.to_string_lossy().starts_with(r"\\")
                        {
                            return Err("Local test catalog requires a local absolute path and a 127.0.0.1 listener.".into());
                        }
                        sipibrain::agent_connection::Catalog::fixture(path)
                    } else {
                        sipibrain::agent_connection::Catalog::default()
                    }
                }
                #[cfg(not(feature = "local-connection-fixture"))]
                sipibrain::agent_connection::Catalog::default()
            };
            let nexus_exchange = if let Some(path) =
                std::env::var_os("SIPIBRAIN_NEXUS_EXCHANGE_CONFIG")
            {
                if bound.ip() != std::net::Ipv4Addr::LOCALHOST {
                    return Err(
                        "SIPI Nexus exchange requires an IPv4 loopback listener.".into(),
                    );
                }
                Some(sipibrain::nexus_exchange::NexusExchangeRuntime::from_config_file(
                    &PathBuf::from(path),
                )?)
            } else {
                None
            };
            let nexus_gate = sipibrain::nexus_connection::NexusGate::load(&pool)
                .await
                .map_err(|_| "Cannot load the SIPI Nexus connection.")?;
            tokio::spawn(nexus_gate.clone().run(pool.clone()));
            let app = api::application_with_nexus_exchange(
                pool.clone(),
                &origin,
                &static_dir,
                catalog,
                sipibrain::windows_vault::from_environment(),
                sipibrain::semantic_search::SemanticRuntime::default(),
                nexus_exchange,
                nexus_gate,
            )
            .await?;
            eprintln!("Synthetic data only. Local server: {origin}");
            axum::serve(listener, app)
                .with_graceful_shutdown(async {
                    let _ = tokio::signal::ctrl_c().await;
                })
                .await
                .map_err(|_| "Server stopped with an error.")?;
        }
    }
    pool.close().await;
    Ok(())
}
