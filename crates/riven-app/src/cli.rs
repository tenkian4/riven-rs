//! Lightweight container CLI subcommands (`riven auth ...`) for break-glass
//! admin recovery without restarting the running server.

use anyhow::{Result, bail};

fn print_usage() {
    println!(
        "Usage: riven auth <command> [options]\n\n\
         Commands:\n\
         \x20 list-admins                                List admin users and auth status\n\
         \x20 enable-password-login                      Force password login on in DB settings\n\
         \x20 disable-password-login                     Return password login to 'auto' in DB settings\n\
         \x20 reset-admin [--username <name>] [--generate | --password <pw>]\n\
         \x20                                            Reset an admin's password, revoke sessions,\n\
         \x20                                            and re-enable password login in DB"
    );
}

/// If the process was invoked with a CLI subcommand (`riven auth ...`), execute
/// it and return `Ok(true)` so `main()` exits cleanly instead of starting the
/// server. Returns `Ok(false)` for normal server startup.
pub async fn maybe_run() -> Result<bool> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(first) = args.first().map(String::as_str) else {
        return Ok(false);
    };
    if first != "auth" {
        return Ok(false);
    }

    let sub = args.get(1).map(String::as_str).unwrap_or("--help");
    if matches!(sub, "-h" | "--help" | "help") {
        print_usage();
        return Ok(true);
    }

    let settings = riven_core::settings::RivenSettings::load()?;
    let db = riven_db::connect(&settings.database_url).await?;
    riven_db::run_migrations(&db).await?;

    match sub {
        "list-admins" => {
            riven_api::auth_recovery::list_admins().await?;
        }
        "enable-password-login" => {
            riven_api::auth_recovery::set_password_login_mode("enabled").await?;
        }
        "disable-password-login" => {
            riven_api::auth_recovery::set_password_login_mode("auto").await?;
        }
        "reset-admin" => {
            let mut username: Option<String> = None;
            let mut password: Option<String> = None;
            let mut generate = false;

            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--username" | "-u" => {
                        i += 1;
                        let val = args
                            .get(i)
                            .ok_or_else(|| anyhow::anyhow!("--username requires a value"))?;
                        username = Some(val.clone());
                    }
                    "--password" | "-p" => {
                        i += 1;
                        let val = args
                            .get(i)
                            .ok_or_else(|| anyhow::anyhow!("--password requires a value"))?;
                        password = Some(val.clone());
                    }
                    "--generate" | "-g" => {
                        generate = true;
                    }
                    "-h" | "--help" => {
                        print_usage();
                        return Ok(true);
                    }
                    other if !other.starts_with('-') && username.is_none() => {
                        username = Some(other.to_string());
                    }
                    other => bail!("unknown argument for reset-admin: {other}"),
                }
                i += 1;
            }

            riven_api::auth_recovery::reset_admin(username.as_deref(), password, generate).await?;
        }
        other => {
            print_usage();
            bail!("unknown auth subcommand: {other}");
        }
    }

    Ok(true)
}
