use crate::models::{ApiError, CompanyAction, ErrorCode, SubjectKind, User};
use sqlx::{PgConnection, PgPool};

pub async fn require_assignment(
    pool: &PgPool,
    user: &User,
    wiki_id: &str,
) -> Result<(), ApiError> {
    let mut connection = pool.acquire().await?;
    assignment_on(&mut connection, &user.id, wiki_id).await
}
pub async fn assignment_on(
    connection: &mut PgConnection,
    user_id: &str,
    wiki_id: &str,
) -> Result<(), ApiError> {
    let assigned: bool = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1 FROM wiki_assignments a
            JOIN users u ON u.id = a.user_id
            JOIN wikis w ON w.id = a.wiki_id
            JOIN agents g ON g.id = w.agent_id
            WHERE a.user_id = $1 AND a.wiki_id = $2 AND u.active = true AND g.active = true
        )",
    )
    .bind(user_id)
    .bind(wiki_id)
    .fetch_one(connection)
    .await?;
    if !assigned {
        return Err(ApiError(ErrorCode::NotFound));
    }
    Ok(())
}

/// Unified wiki access check supporting SIPI Nexus detected agents (FR-005, FR-006):
/// - `source_origin = 'sipi_nexus'`: any active user can read (including revoked/absent history),
///   while writes are allowed only for active/unavailable agents and rejected with 403 for revoked/absent.
/// - `source_origin = 'local_seed'`: preserves legacy `wiki_assignments` rules; once Nexus detection is
///   configured, legacy agents absent from Nexus remain readable (if assigned) in read-only mode.
pub async fn wiki_access_on(
    connection: &mut PgConnection,
    user_id: &str,
    wiki_id: &str,
    require_write: bool,
) -> Result<(), ApiError> {
    let user_active: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id = $1 AND active = true)")
            .bind(user_id)
            .fetch_one(&mut *connection)
            .await?;
    if !user_active {
        return Err(ApiError(ErrorCode::NotFound));
    }

    let agent_row: Option<(String, String, bool)> = sqlx::query_as(
        "SELECT g.source_origin, g.nexus_status, g.active
         FROM wikis w
         JOIN agents g ON g.id = w.agent_id
         WHERE w.id = $1",
    )
    .bind(wiki_id)
    .fetch_optional(&mut *connection)
    .await?;

    let Some((source_origin, nexus_status, active)) = agent_row else {
        return Err(ApiError(ErrorCode::NotFound));
    };

    if source_origin == "sipi_nexus" {
        if require_write && (!active || matches!(nexus_status.as_str(), "revoked" | "absent")) {
            return Err(ApiError(ErrorCode::Forbidden));
        }
        return Ok(());
    }

    let assigned: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM wiki_assignments WHERE user_id = $1 AND wiki_id = $2)",
    )
    .bind(user_id)
    .bind(wiki_id)
    .fetch_one(&mut *connection)
    .await?;
    if !assigned {
        return Err(ApiError(ErrorCode::NotFound));
    }

    let nexus_configured: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM nexus_detection_config WHERE id = 1)")
            .fetch_one(&mut *connection)
            .await?;
    if nexus_configured {
        if require_write {
            return Err(ApiError(ErrorCode::Forbidden));
        }
        return Ok(());
    }

    if !active {
        return Err(ApiError(ErrorCode::NotFound));
    }
    Ok(())
}

pub async fn admin_on(connection: &mut PgConnection, user_id: &str) -> Result<(), ApiError> {
    let admin: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM users WHERE id = $1 AND active = true AND role = 'admin')",
    )
    .bind(user_id)
    .fetch_one(connection)
    .await?;
    if !admin {
        return Err(ApiError(ErrorCode::Forbidden));
    }
    Ok(())
}

pub async fn require_company_permission_manager(
    connection: &mut PgConnection,
    user_id: &str,
) -> Result<(), ApiError> {
    let designated: bool = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1 FROM company_permission_managers m
            JOIN users u ON u.id = m.user_id
            WHERE m.user_id = $1 AND m.active = true AND u.active = true
        )",
    )
    .bind(user_id)
    .fetch_one(connection)
    .await?;
    if !designated {
        return Err(ApiError(ErrorCode::Forbidden));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn require_company_permission(
    connection: &mut PgConnection,
    subject_kind: SubjectKind,
    subject_id: &str,
    wiki_id: &str,
    company_id: &str,
    project_id: Option<&str>,
    action: CompanyAction,
    purpose: Option<&str>,
    now: i64,
) -> Result<(), ApiError> {
    let kind_str = match subject_kind {
        SubjectKind::User => "user",
        SubjectKind::Agent => "agent",
    };
    let action_str = match action {
        CompanyAction::Read => "read",
        CompanyAction::Write => "write",
        CompanyAction::Export => "export",
        CompanyAction::Receive => "receive",
    };
    let active_subject: bool = match subject_kind {
        SubjectKind::User => {
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id = $1 AND active = true)")
                .bind(subject_id)
                .fetch_one(&mut *connection)
                .await?
        }
        SubjectKind::Agent => {
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM agents WHERE id = $1 AND active = true)")
                .bind(subject_id)
                .fetch_one(&mut *connection)
                .await?
        }
    };
    if !active_subject {
        return Err(ApiError(ErrorCode::Forbidden));
    }
    let allowed: bool = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1 FROM company_permissions p
            WHERE p.subject_kind = $1
              AND p.subject_id = $2
              AND p.wiki_id = $3
              AND p.company_id = $4
              AND p.action = $5
              AND p.revoked_at IS NULL
              AND (p.expires_at IS NULL OR p.expires_at > $6)
              AND (p.project_id IS NULL OR p.project_id = $7)
              AND ($5 NOT IN ('export', 'receive') OR (p.purpose IS NOT NULL AND p.purpose = $8))
        )",
    )
    .bind(kind_str)
    .bind(subject_id)
    .bind(wiki_id)
    .bind(company_id)
    .bind(action_str)
    .bind(now)
    .bind(project_id)
    .bind(purpose)
    .fetch_one(connection)
    .await?;
    if !allowed {
        return Err(ApiError(ErrorCode::Forbidden));
    }
    Ok(())
}

pub async fn require_global_publication_approver(
    connection: &mut PgConnection,
    user_id: &str,
) -> Result<(), ApiError> {
    let designated: bool = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1 FROM global_publication_approvers a
            JOIN users u ON u.id = a.user_id
            WHERE a.user_id = $1 AND a.active = true AND u.active = true
        )",
    )
    .bind(user_id)
    .fetch_one(connection)
    .await?;
    if !designated {
        return Err(ApiError(ErrorCode::Forbidden));
    }
    Ok(())
}
