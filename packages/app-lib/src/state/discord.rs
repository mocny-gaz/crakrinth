use std::sync::{Arc, LazyLock, Mutex, atomic::AtomicBool};
use std::time::Duration;

use discord_rich_presence::{DiscordIpc, DiscordIpcClient, activity::Activity};
use tokio::sync::{Notify, RwLock};

use crate::State;
use crate::api::worlds::WorldDetails;
use crate::state::extra_settings;

/// The Discord application that shows up as "Playing Crakrinth"
const DISCORD_APP_ID: &str = "1577681438252212395";
/// How often the presence is compared with what the game is doing
const PRESENCE_POLL: Duration = Duration::from_secs(15);
const MAX_LINE_LENGTH: usize = 120;

struct ServerJoin {
    instance_id: String,
    host: String,
    port: u16,
}

static LAST_SERVER_JOIN: LazyLock<Mutex<Option<ServerJoin>>> =
    LazyLock::new(|| Mutex::new(None));
static WAKE_PRESENCE: LazyLock<Notify> = LazyLock::new(Notify::new);

/// Remembers the server the game is connecting to
pub fn note_server_join(instance_id: &str, host: &str, port: u16) {
    if let Ok(mut last) = LAST_SERVER_JOIN.lock() {
        *last = Some(ServerJoin {
            instance_id: instance_id.to_string(),
            host: host.to_string(),
            port,
        });
    }
    WAKE_PRESENCE.notify_one();
}

fn forget_server_join() {
    if let Ok(mut last) = LAST_SERVER_JOIN.lock() {
        *last = None;
    }
}

/// Makes the presence loop look again right away, for example after the
/// friend maker setting changed.
pub fn wake_presence_refresh() {
    WAKE_PRESENCE.notify_one();
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PresenceTarget {
    Singleplayer(String),
    Multiplayer { host: String, port: u16 },
}

fn truncate(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_string();
    }
    let mut cut = value
        .chars()
        .take(max.saturating_sub(1))
        .collect::<String>();
    cut.push('…');
    cut
}

/// Addresses that mean nothing to anyone else, so showing them only noises
/// up the profile.
fn is_private_host(host: &str) -> bool {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if host == "localhost" || host.ends_with(".local") || host.is_empty() {
        return true;
    }
    match host.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(ip)) => {
            ip.is_private() || ip.is_loopback() || ip.is_link_local()
        }
        Ok(std::net::IpAddr::V6(ip)) => ip.is_loopback(),
        Err(_) => false,
    }
}

/// The two lines Discord shows: what is played, and where.
pub(crate) fn presence_lines(
    instance_name: &str,
    target: Option<&PresenceTarget>,
) -> (String, Option<String>) {
    let details =
        truncate(&format!("Playing {instance_name}"), MAX_LINE_LENGTH);
    let state = target.map(|target| match target {
        PresenceTarget::Singleplayer(world) => {
            truncate(&format!("Singleplayer: {world}"), MAX_LINE_LENGTH)
        }
        PresenceTarget::Multiplayer { host, port } => {
            if is_private_host(host) {
                "Multiplayer (local network)".to_string()
            } else if *port == 25565 {
                truncate(&format!("Multiplayer: {host}"), MAX_LINE_LENGTH)
            } else {
                truncate(
                    &format!("Multiplayer: {host}:{port}"),
                    MAX_LINE_LENGTH,
                )
            }
        }
    });
    (details, state)
}

/// What the running instance is doing: an open world wins, because a world
/// that is open means no server is. Otherwise the last server joined.
async fn detect_target(instance_id: &str) -> Option<PresenceTarget> {
    if let Ok(worlds) =
        crate::api::worlds::get_instance_worlds(instance_id).await
        && let Some(world) = worlds.into_iter().find(|world| {
            matches!(
                world.details,
                WorldDetails::Singleplayer { locked: true, .. }
            )
        })
    {
        // Whatever server was joined before is over once a world is open
        forget_server_join();
        return Some(PresenceTarget::Singleplayer(world.name));
    }

    let last = LAST_SERVER_JOIN.lock().ok()?;
    last.as_ref()
        .filter(|join| join.instance_id == instance_id)
        .map(|join| PresenceTarget::Multiplayer {
            host: join.host.clone(),
            port: join.port,
        })
}

/// Keeps the Discord status in step with the game: in the world or on the
/// server, when the friend maker setting is on.
pub fn spawn_presence_loop() {
    tokio::spawn(async move {
        let mut shown: Option<(String, String)> = None;
        loop {
            tokio::select! {
                () = tokio::time::sleep(PRESENCE_POLL) => {}
                () = WAKE_PRESENCE.notified() => {}
            }
            if let Err(error) = presence_tick(&mut shown).await {
                tracing::debug!("Discord presence update failed: {error}");
            }
        }
    });
}

async fn presence_tick(
    shown: &mut Option<(String, String)>,
) -> crate::Result<()> {
    let state = State::get().await?;
    let running = state.process_manager.get_all();
    let Some(process) = running.first() else {
        forget_server_join();
        *shown = None;
        return Ok(());
    };

    let settings = crate::state::Settings::get(&state.pool).await?;
    if !settings.discord_rpc {
        *shown = None;
        return Ok(());
    }

    let friend_maker = extra_settings::get_bool(
        &state.pool,
        extra_settings::DISCORD_FRIEND_MAKER,
        true,
    )
    .await?;
    let target = if friend_maker {
        detect_target(&process.instance_id).await
    } else {
        None
    };
    let (details, line) =
        presence_lines(&process.instance_name, target.as_ref());

    match line {
        Some(line) => {
            let wanted = (details.clone(), line.clone());
            if shown.as_ref() != Some(&wanted) {
                state
                    .discord_rpc
                    .set_detailed_activity(&details, &line, true)
                    .await?;
                *shown = Some(wanted);
            }
        }
        None => {
            // Back to the plain "Playing" line, once
            if shown.take().is_some() {
                state.discord_rpc.set_activity(&details, true).await?;
            }
        }
    }
    Ok(())
}

pub struct DiscordGuard {
    client: Arc<RwLock<DiscordIpcClient>>,
    connected: Arc<AtomicBool>,
}

impl DiscordGuard {
    /// Initialize discord IPC client, and attempt to connect to it
    /// If it fails, it will still return a DiscordGuard, but the client will be unconnected
    pub fn init() -> crate::Result<DiscordGuard> {
        let dipc = DiscordIpcClient::new(DISCORD_APP_ID);

        Ok(DiscordGuard {
            client: Arc::new(RwLock::new(dipc)),
            connected: Arc::new(AtomicBool::new(false)),
        })
    }

    /// If the client failed connecting during init(), this will check for connection and attempt to reconnect
    /// This MUST be called first in any client method that requires a connection, because those can PANIC if the client is not connected
    /// (No connection is different than a failed connection, the latter will not panic and can be retried)
    pub async fn retry_if_not_ready(&self) -> bool {
        let mut client = self.client.write().await;
        if !self.connected.load(std::sync::atomic::Ordering::Relaxed) {
            if client.connect().is_ok() {
                self.connected
                    .store(true, std::sync::atomic::Ordering::Relaxed);
                return true;
            }
            return false;
        }
        true
    }

    /// Set the activity to the given message
    /// First checks if discord is disabled, and if so, clear the activity instead
    pub async fn set_activity(
        &self,
        msg: &str,
        reconnect_if_fail: bool,
    ) -> crate::Result<()> {
        // Check if discord is disabled, and if so, clear the activity instead
        let state = State::get().await?;
        let settings = crate::state::Settings::get(&state.pool).await?;
        if !settings.discord_rpc {
            Ok(self.clear_activity(true).await?)
        } else {
            Ok(self.force_set_activity(msg, reconnect_if_fail).await?)
        }
    }

    /// Sets the activity to the given message, regardless of if discord is disabled or offline
    /// Should not be used except for in the above method, or if it is already known that discord is enabled (specifically for state initialization) and we are connected to the internet
    pub async fn force_set_activity(
        &self,
        msg: &str,
        reconnect_if_fail: bool,
    ) -> crate::Result<()> {
        self.apply_activity(Activity::new().state(msg), reconnect_if_fail)
            .await
    }

    /// Sets a two line activity: `details` on top and `state_line` below it.
    /// Does nothing while discord is disabled.
    pub async fn set_detailed_activity(
        &self,
        details: &str,
        state_line: &str,
        reconnect_if_fail: bool,
    ) -> crate::Result<()> {
        let state = State::get().await?;
        let settings = crate::state::Settings::get(&state.pool).await?;
        if !settings.discord_rpc {
            return self.clear_activity(true).await;
        }
        self.apply_activity(
            Activity::new().details(details).state(state_line),
            reconnect_if_fail,
        )
        .await
    }

    async fn apply_activity(
        &self,
        activity: Activity<'_>,
        reconnect_if_fail: bool,
    ) -> crate::Result<()> {
        // Attempt to connect if not connected. Do not continue if it fails, as the client.set_activity can panic if it never was connected
        if !self.retry_if_not_ready().await {
            return Ok(());
        }

        // Attempt to set the activity
        // If the existing connection fails, attempt to reconnect and try again
        let mut client: tokio::sync::RwLockWriteGuard<'_, DiscordIpcClient> =
            self.client.write().await;
        let res = client.set_activity(activity.clone());

        if reconnect_if_fail {
            if let Err(_e) = res {
                client.reconnect()?;
                return Ok(client.set_activity(activity)?); // try again, but don't reconnect if it fails again
            }
        } else {
            res?;
        }

        Ok(())
    }

    /// Clear the activity entirely ('disabling' the RPC until the next set_activity)
    pub async fn clear_activity(
        &self,
        reconnect_if_fail: bool,
    ) -> crate::Result<()> {
        // Attempt to connect if not connected. Do not continue if it fails, as the client.clear_activity can panic if it never was connected
        if !self.retry_if_not_ready().await {
            return Ok(());
        }

        // Attempt to clear the activity
        // If the existing connection fails, attempt to reconnect and try again
        let mut client = self.client.write().await;
        let res = client.clear_activity();

        if reconnect_if_fail {
            if res.is_err() {
                client.reconnect()?;
                return Ok(client.clear_activity()?); // try again, but don't reconnect if it fails again
            }
        } else {
            res?;
        }
        Ok(())
    }

    /// Clear the activity, but if there is a running profile, set the activity to that instead
    pub async fn clear_to_default(
        &self,
        reconnect_if_fail: bool,
    ) -> crate::Result<()> {
        let state = State::get().await?;

        let settings = crate::state::Settings::get(&state.pool).await?;
        if !settings.discord_rpc {
            println!("Discord is disabled, clearing activity");
            return self.clear_activity(true).await;
        }

        let running_instances = state.process_manager.get_all();
        if let Some(existing_child) = running_instances.first() {
            self.set_activity(
                &format!("Playing {}", existing_child.instance_name),
                reconnect_if_fail,
            )
            .await?;
        } else {
            self.set_activity("Idling...", reconnect_if_fail).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(host: &str, port: u16) -> PresenceTarget {
        PresenceTarget::Multiplayer {
            host: host.to_string(),
            port,
        }
    }

    #[test]
    fn plain_presence_has_no_second_line() {
        let (details, line) = presence_lines("My Pack", None);
        assert_eq!(details, "Playing My Pack");
        assert_eq!(line, None);
    }

    #[test]
    fn singleplayer_shows_the_world() {
        let target = PresenceTarget::Singleplayer("New World".into());
        let (_, line) = presence_lines("Pack", Some(&target));
        assert_eq!(line.as_deref(), Some("Singleplayer: New World"));
    }

    #[test]
    fn multiplayer_shows_the_address_and_hides_the_default_port() {
        let (_, line) =
            presence_lines("Pack", Some(&server("play.example.net", 25565)));
        assert_eq!(line.as_deref(), Some("Multiplayer: play.example.net"));
        let (_, line) =
            presence_lines("Pack", Some(&server("play.example.net", 25570)));
        assert_eq!(
            line.as_deref(),
            Some("Multiplayer: play.example.net:25570")
        );
    }

    #[test]
    fn private_addresses_are_not_shown() {
        for host in [
            "192.168.1.20",
            "10.0.0.5",
            "127.0.0.1",
            "localhost",
            "my-pc.local",
            "172.16.4.2",
        ] {
            let (_, line) = presence_lines("Pack", Some(&server(host, 25565)));
            assert_eq!(
                line.as_deref(),
                Some("Multiplayer (local network)"),
                "{host}"
            );
        }
        let (_, line) = presence_lines("Pack", Some(&server("8.8.8.8", 25565)));
        assert_eq!(line.as_deref(), Some("Multiplayer: 8.8.8.8"));
    }

    #[test]
    fn long_names_are_cut_to_what_discord_accepts() {
        let long = "w".repeat(500);
        let target = PresenceTarget::Singleplayer(long);
        let (details, line) = presence_lines(&"i".repeat(500), Some(&target));
        assert!(details.chars().count() <= MAX_LINE_LENGTH);
        assert!(line.unwrap().chars().count() <= MAX_LINE_LENGTH);
    }

    #[test]
    fn truncation_keeps_whole_characters() {
        assert_eq!(truncate("héllo wörld", 6), "héllo…");
        assert_eq!(truncate("short", 10), "short");
    }
}
