
//! First-boot seeding — the port of `portal.seed`. Idempotent. Run from the entrypoint
//! (`portal-api seed`) before the API starts, so the supervised workers never race an empty
//! users table.

use sqlx::PgPool;

use crate::config::Settings;

/// Create the first admin from `ADMIN_EMAIL`/`ADMIN_PASSWORD`. Does nothing if any user exists.
pub async fn seed_admin(pool: &PgPool, settings: &Settings) -> anyhow::Result<()> {
    let email = &settings.admin_email;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(pool)
        .await?;
    if count > 0 {
        tracing::info!("seed: {count} user(s) already present, skipping");
        return Ok(());
    }
    let hash = bcrypt::hash(&settings.admin_password, bcrypt::DEFAULT_COST)?;
    // is_active has no DB default (SQLAlchemy sets it at the model level); set it here.
    sqlx::query("INSERT INTO users (email, password_hash, is_active) VALUES ($1, $2, true)")
        .bind(email)
        .bind(&hash)
        .execute(pool)
        .await?;
    tracing::info!("seed: created admin {email}");
    Ok(())
}

/// Make sure the single `app_settings` row exists, so Settings has a row to read and update.
pub async fn ensure_settings_row(pool: &PgPool) -> anyhow::Result<()> {
    sqlx::query("INSERT INTO app_settings (id) SELECT gen_random_uuid() WHERE NOT EXISTS (SELECT 1 FROM app_settings)")
        .execute(pool)
        .await?;
    Ok(())
}
