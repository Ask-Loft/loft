//! An incomplete registration is a start in progress. Never count it as a failed probe.
use super::super::{Address, Listener, held, listener, serve, token};
use super::{Budget, Failure, ServeArgs, Started, discovery, page, running};
use loft_ports::clock::Clock as _;
use loft_ports::lock::Locked;
use page::Running;
use std::time::Duration;
use yardlog_store::home::{Home, HomeFile};

pub(in crate::yard::serve) fn select(
    home: &Home,
    args: &ServeArgs,
    mut budget: Budget,
) -> Result<Started, Failure> {
    if let Some(ms) = args.remaining_ms {
        budget.0 = budget
            .0
            .min(super::clock().elapsed() + Duration::from_millis(ms).min(super::WAITING));
    }
    let _guard = budget.acquire(home)?;
    if args.independent.is_none() && args.session.is_none() {
        home.remove(HomeFile::Paused)?;
    } else if super::paused(home, None)? {
        return Ok(Started::Stopped);
    }
    let history = super::history::History::read(home);
    let automatic =
        args.independent == Some(super::super::Origin::Automatic) || args.session.is_some();
    history.allow(args.port, automatic)?;
    let result = transition(home, args, &budget);
    history.record(home, args.port, automatic, &result);
    result
}

fn transition(home: &Home, args: &ServeArgs, budget: &Budget) -> Result<Started, Failure> {
    let mut addresses = if args.join {
        saved(&page::last_listen(home)?)?
    } else {
        args.listen.clone()
    };
    let mut previous = None;
    let mut request = None;
    let mut bound = None;
    loop {
        match page::quiet(home)? {
            Ok(lock) => {
                if args.join && previous.is_none() {
                    addresses = saved(&page::last_listen(home)?)?;
                }
                return bind(home, lock, args.port, &addresses, bound, previous.as_ref());
            }
            Err(Some(server)) if previous.is_none() => {
                let action = decide(home, args, &server, budget)?;
                match action {
                    Action::Join => return Ok(running(&server)),
                    Action::Retry => continue,
                    Action::Replace if args.join => addresses = saved(&server.listen)?,
                    Action::Replace => {}
                }
                if server.port == args.port {
                    listener::check_new(args.port, &addresses, &server.listen)
                        .map_err(|e| held(args.port, &e))?;
                } else {
                    bound = Some(
                        listener::listen(args.port, &addresses).map_err(|e| held(args.port, &e))?,
                    );
                }
                token(home)?;
                if page::running(home)?.as_ref() != Some(&server) {
                    bound = None;
                    continue;
                }
                let replace = args.replace || !discovery::against_ours(&server.version).is_lt();
                // Allow a poll, a full graceful drain, and time to bind and verify.
                if budget.left() < Duration::from_millis(1500) {
                    return Err(Failure::one(
                        "stop",
                        format!(
                            "Too little time to replace the server on port {} safely. Run `loft yard start` again.",
                            server.port
                        ),
                    ));
                }
                request = Some(discovery::request_stop(home, replace, &server)?);
                previous = Some(server);
            }
            Err(Some(server)) if Some(&server) != previous.as_ref() => {
                if healthy(home, &server, budget) {
                    return Ok(running(&server));
                }
                previous = None;
                bound = None;
            }
            Err(_) => {}
        }
        if let Err(timeout) = budget.wait_for_server(home, previous.as_ref()) {
            if let Some(ours) = request {
                home.remove_stop_request(&ours)?;
            }
            return Err(timeout);
        }
    }
}

enum Action {
    Join,
    Retry,
    Replace,
}

fn healthy(home: &Home, server: &Running, budget: &Budget) -> bool {
    page::post::healthy(home, server, budget.left().min(Duration::from_secs(1)))
}

fn decide(
    home: &Home,
    args: &ServeArgs,
    server: &Running,
    budget: &Budget,
) -> Result<Action, Failure> {
    let order = discovery::against_ours(&server.version);
    if args.replace || order.is_lt() {
        return Ok(Action::Replace);
    }
    for attempt in 0..3 {
        if attempt > 0 {
            budget.wait(Some(server))?;
        }
        if page::running(home)?.as_ref() != Some(server) {
            return Ok(Action::Retry);
        }
        if healthy(home, server, budget) {
            return Ok(
                if order.is_eq() && !args.join && server.listen != listener::recorded(&args.listen)
                {
                    Action::Replace
                } else {
                    Action::Join
                },
            );
        }
        if order.is_gt() {
            return Err(Failure::one(
                "port",
                format!(
                    "A newer server on port {} did not answer. Run `loft yard doctor` before replacing it.",
                    server.port
                ),
            ));
        }
    }
    Ok(Action::Replace)
}

pub(super) fn saved(last: &[String]) -> Result<Vec<Address>, Failure> {
    last.iter()
        .map(|text| {
            listener::parse_address(text).map_err(|reason| {
                Failure::one(
                    "port",
                    format!(
                        "Saved listening address refused {reason} Run `loft yard serve` for loopback only."
                    ),
                )
            })
        })
        .collect()
}

fn bind(
    home: &Home,
    lock: Locked,
    port: u16,
    addresses: &[Address],
    bound: Option<Listener>,
    previous: Option<&Running>,
) -> Result<Started, Failure> {
    let pending = serde_json::json!({
        "pid": std::process::id(),
        "version": crate::machine::version::VERSION,
        "listen": page::last_listen(home)?,
    });
    home.write(HomeFile::Server, pending.to_string().as_bytes())?;
    let listener = bound.map_or_else(|| listener::listen(port, addresses), Ok);
    match listener {
        Ok(listener) => serve(home.clone(), lock, port, addresses, listener, false),
        Err(error) => {
            let Some(old) = previous else {
                return Err(held(port, &error));
            };
            if home.read(HomeFile::Paused)?.is_none()
                && let Ok(listener) = listener::listen(old.port, &[])
            {
                return serve(home.clone(), lock, old.port, &[], listener, true);
            }
            Err(Failure::one(
                "port",
                format!(
                    "Could not bind port {port} and service was not restored. Run `loft yard doctor`."
                ),
            ))
        }
    }
}
