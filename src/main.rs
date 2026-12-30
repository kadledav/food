//! `food` runs the server, `food healthcheck` asks a running one,
//! `food reset-password NAME` prints a new password for an account, and
//! `food google [NAME E-MAIL]` says who may log in by Google or lets somebody.
//! Both let a blocked account in again, with `--admin` as an administrator.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::process::ExitCode;
use std::time::Duration;

use food::config::{Config, database_from_env, is_only_google};
use food::server::{self, Limits};
use food::{Claim, Restored, Service, google_accounts, invite_by_google, reset_password};
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::watch;
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

fn main() -> ExitCode {
    // Only the app's own messages: libraries could write what was sent.
    let own = Targets::new().with_target("food", LevelFilter::INFO);
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_ansi(false))
        .with(own)
        .init();
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    let result = match arguments[..] {
        [] => serve(),
        ["healthcheck"] => healthcheck(),
        ["reset-password", name] => print_new_password(name, false),
        ["reset-password", name, ADMIN] => print_new_password(name, true),
        ["google"] => print_google_accounts(),
        ["google", name, email] => invite(name, email, false),
        ["google", name, email, ADMIN] => invite(name, email, true),
        _ => Err(
            "usage: food [healthcheck | reset-password NAME [--admin] | \
             google [NAME E-MAIL [--admin]]]"
                .into(),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// The account is to manage the others.
const ADMIN: &str = "--admin";

type Outcome = Result<(), Box<dyn std::error::Error>>;

fn serve() -> Outcome {
    let config = Config::from_env()?;
    if config.public_hosts.is_empty() {
        tracing::warn!(
            "FOOD_PUBLIC_HOST is not set: any host name is accepted and the login \
             cookie also travels over plain HTTP"
        );
    }
    if config.analysis.is_none() {
        tracing::warn!("FOOD_ANTHROPIC_API_KEY is not set: meals are not estimated");
    }
    let listen = config.listen;
    // Until the end of the process.
    let _claim = Claim::take(&config.database)?;
    let service = Service::new(config)?;
    if let Some(code) = &service.setup_code {
        tracing::info!("no account yet; the code to create the administrator: {code}");
    }
    // One thread is plenty for a few people and keeps the memory use small.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .max_blocking_threads(4)
        .thread_keep_alive(Duration::from_secs(1))
        .build()?;
    runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind(listen).await?;
        tracing::info!("listening on {}", listener.local_addr()?);
        let mut terminate = signal(SignalKind::terminate())?;
        let (stop, stopped) = watch::channel(());
        let stopped = || {
            let mut stopped = stopped.clone();
            // An error means that `stop` was dropped.
            async move { while stopped.changed().await.is_ok() {} }
        };
        tokio::join!(
            async move {
                tokio::select! {
                    _ = terminate.recv() => {}
                    _ = tokio::signal::ctrl_c() => {}
                }
                drop(stop);
            },
            server::serve(listener, service.router, Limits::default(), stopped()),
            service.background.run(stopped()),
        );
        Ok(())
    })
}

fn healthcheck() -> Outcome {
    let port = std::env::var("FOOD_LISTEN")
        .ok()
        .and_then(|listen| listen.parse::<SocketAddr>().ok())
        .map_or(8080, |listen| listen.port());
    let limit = Duration::from_secs(3);
    let mut stream = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), limit)?;
    stream.set_read_timeout(Some(limit))?;
    stream.write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer)?;
    if answer.starts_with("HTTP/1.1 200") {
        Ok(())
    } else {
        Err("not healthy".into())
    }
}

fn print_new_password(name: &str, is_admin: bool) -> Outcome {
    if is_only_google()? {
        return Err(
            "Hesla se tu nepoužívají (FOOD_LOGIN=google). Pusť ho dovnitř přes Google: \
             /food google JMÉNO E-MAIL"
                .into(),
        );
    }
    let (password, restored) = reset_password(&database_from_env(), name, is_admin)?;
    writeln!(
        std::io::stdout(),
        "Nové heslo: {password}\nÚčet je všude odhlášený, druhý krok přihlášení má vypnutý a Google odpojený."
    )?;
    say_restored(&restored)
}

fn say_restored(restored: &Restored) -> Outcome {
    let mut out = std::io::stdout();
    if restored.was_blocked {
        writeln!(out, "Účet byl zablokovaný, už není.")?;
    }
    if restored.became_admin {
        writeln!(out, "Je z něj správce.")?;
    }
    if !restored.is_admin {
        writeln!(
            out,
            "Účty nespravuje. Má-li být správce, spusť to znovu a na konec přidej {ADMIN}."
        )?;
    }
    if restored.was_blocked || restored.became_admin {
        writeln!(
            out,
            "Jestli o to přišel cizím zásahem, projdi příkazem /food google, kdo je tu správce."
        )?;
    }
    Ok(())
}

fn print_google_accounts() -> Outcome {
    write!(
        std::io::stdout(),
        "{}",
        google_accounts(&database_from_env())?
    )?;
    Ok(())
}

fn invite(name: &str, email: &str, is_admin: bool) -> Outcome {
    let (email, restored) = invite_by_google(&database_from_env(), name, email, is_admin)?;
    writeln!(
        std::io::stdout(),
        "Účet {name} teď otevře Google s e-mailem {email}. Všude je odhlášený, klíče \
         pro Zkratky i ke čtení má zrušené a druhý krok přihlášení vypnutý. Pozvánka platí 14 dní."
    )?;
    let password = if is_only_google()? {
        "Kdybys přihlašování heslem jednou vrátil: účet, který vznikl bez hesla, ho dostane až \
         příkazem /food reset-password JMÉNO, a ten Google odpojí."
    } else {
        "Dosavadní heslo platí dál a teď stačí samo. Může-li ho znát někdo jiný, spusť \
         /food reset-password JMÉNO a pak tenhle příkaz znovu."
    };
    writeln!(std::io::stdout(), "{password}")?;
    say_restored(&restored)
}
