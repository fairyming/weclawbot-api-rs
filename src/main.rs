mod api;
mod config;
mod models;
mod qr_login;
mod weixin;

use clap::Parser;
use config::{generate_token, load_config, new_shared_config, save_config, DEFAULT_CONFIG_PATH};
use qr_login::do_qr_login;
use std::sync::Arc;
use tokio::sync::Mutex;
use weixin::monitor_weixin;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// API server port
    #[arg(short, long, default_value_t = 26322)]
    port: u16,
}

#[tokio::main]
async fn main() {
    let args = Args::parse();

    let config = new_shared_config();
    let config_path = DEFAULT_CONFIG_PATH.to_string();
    let active_user: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));

    // Initialize config directory
    if let Some(parent) = std::path::Path::new(&config_path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    // Load config
    if let Err(e) = load_config(&config, &config_path).await {
        eprintln!("Warning: Failed to load config: {}", e);
    }

    // Check if we need to do QR login
    {
        let cfg = config.lock().await;
        if cfg.bots.is_empty() {
            println!("No login bots found. Starting QR Code login...");
        } else {
            println!("Loaded {} bots.", cfg.bots.len());
        }
    }

    // Auto select single bot
    {
        let mut cfg = config.lock().await;
        if cfg.bots.len() == 1 {
            for bot_id in cfg.bots.keys() {
                *active_user.lock().await = bot_id.clone();
                println!("Auto selected single bot: {}", bot_id);
            }
        }

        // Generate API token for users without one
        for user in cfg.bots.values_mut() {
            if user.api_token.is_empty() {
                user.api_token = generate_token(16);
            }
        }
    }

    let _ = save_config(&config, &config_path).await;

    // Setup signal handler for graceful shutdown
    let config_shutdown = config.clone();
    let config_path_shutdown = config_path.clone();
    tokio::spawn(async move {
        match tokio::signal::ctrl_c().await {
            Ok(()) => {
                println!("\nReceived shutdown signal. Saving config and exiting...");
                let _ = save_config(&config_shutdown, &config_path_shutdown).await;
                std::process::exit(0);
            }
            Err(_) => {}
        }
    });

    // Start monitors for existing bots
    let bot_ids: Vec<String> = {
        let cfg = config.lock().await;
        cfg.bots.keys().cloned().collect()
    };

    for bot_id in &bot_ids {
        println!("[Bot: {}] Started listening for messages...", bot_id);
    }

    for bot_id in bot_ids {
        let config_clone = config.clone();
        let config_path_clone = config_path.clone();
        tokio::spawn(async move {
            monitor_weixin(config_clone, bot_id, config_path_clone).await;
        });
    }

    // Start API server in background
    let api_state = Arc::new(api::AppState {
        config: config.clone(),
        client: reqwest::Client::new(),
    });
    let port = args.port;
    println!("API Server listening on http://0.0.0.0:{}", port);
    tokio::spawn(async move {
        api::start_api_server(api_state, port).await;
    });

    // Start console reader in a blocking thread
    let config_console = config.clone();
    let config_path_console = config_path.clone();
    let active_user_console = active_user.clone();

    tokio::task::spawn_blocking(move || {
        console_reader_blocking(config_console, config_path_console, active_user_console);
    });

    // Keep main alive
    loop {
        tokio::time::sleep(tokio::time::Duration::from_secs(3600)).await;
    }
}

fn console_reader_blocking(
    config: config::SharedConfig,
    config_path: String,
    active_user: Arc<Mutex<String>>,
) {
    use std::io::{self, Write};

    let rt = tokio::runtime::Handle::current();

    println!("\nConsole commands:");
    println!("  /login       - Scan QR code to add a new user/bot.");
    println!("  /bots        - List all logged-in bots and select active one.");
    println!("  /bot <num>   - Select bot by list index.");
    println!("  /del <num>   - Delete bot by list index.");
    println!("  [Text]       - Send message using active user to themselves.");
    print!("\n> ");
    let _ = io::stdout().flush();

    let stdin = io::stdin();
    let mut line = String::new();

    loop {
        line.clear();

        match stdin.read_line(&mut line) {
            Ok(0) => {
                println!("\nConsole closed. Running in background...");
                break;
            }
            Ok(_) => {}
            Err(_) => {
                println!("\nConsole error. Running in background...");
                break;
            }
        }

        let text = line.trim();
        if text.is_empty() {
            print!("> ");
            let _ = io::stdout().flush();
            continue;
        }

        if text == "/login" {
            match rt.block_on(do_qr_login(config.clone(), &config_path, active_user.clone())) {
                Ok(bot_id) => {
                    let config_clone = config.clone();
                    let config_path_clone = config_path.clone();
                    rt.spawn(async move {
                        monitor_weixin(config_clone, bot_id, config_path_clone).await;
                    });
                }
                Err(e) => {
                    println!("QR login failed: {}", e);
                }
            }
            print!("> ");
            let _ = io::stdout().flush();
            continue;
        }

        if text == "/bots" {
            rt.block_on(print_bots(&config, &active_user));
            print!("Enter number to select (or enter to cancel): ");
            let _ = io::stdout().flush();

            let mut input = String::new();
            if stdin.read_line(&mut input).is_ok() {
                let input = input.trim();
                if !input.is_empty() {
                    if let Ok(idx) = input.parse::<usize>() {
                        rt.block_on(select_bot(&config, &active_user, idx));
                    }
                }
            }
            print!("> ");
            let _ = io::stdout().flush();
            continue;
        }

        if text.starts_with("/bot ") {
            if let Some(num_str) = text.strip_prefix("/bot ") {
                if let Ok(idx) = num_str.trim().parse::<usize>() {
                    rt.block_on(select_bot(&config, &active_user, idx));
                }
            }
            print!("> ");
            let _ = io::stdout().flush();
            continue;
        }

        if text.starts_with("/del ") {
            if let Some(num_str) = text.strip_prefix("/del ") {
                if let Ok(idx) = num_str.trim().parse::<usize>() {
                    rt.block_on(delete_bot(&config, &active_user, &config_path, idx));
                }
            }
            print!("> ");
            let _ = io::stdout().flush();
            continue;
        }

        if text.starts_with("/") {
            println!("Unknown command. Treating as text message...");
        }

        // Send message
        let user = {
            let current = rt.block_on(active_user.lock()).clone();
            if current.is_empty() {
                println!("No active bot selected. Use '/bots' to select one.");
                print!("> ");
                let _ = io::stdout().flush();
                continue;
            }
            let cfg = rt.block_on(config.lock());
            match cfg.bots.get(&current) {
                Some(u) => u.clone(),
                None => {
                    println!("Active bot not found. Use '/bots' to select one.");
                    print!("> ");
                    let _ = io::stdout().flush();
                    continue;
                }
            }
        };

        if user.ilink_user_id.is_empty() || user.context_token.is_empty() {
            println!("No message context. Please wait for an incoming message first.");
            print!("> ");
            let _ = io::stdout().flush();
            continue;
        }

        let client = reqwest::Client::new();
        match rt.block_on(weixin::send_message(
            &client,
            &user,
            &user.ilink_user_id,
            text,
            &user.context_token,
        )) {
            Ok(_) => println!("Message sent!"),
            Err(e) => println!("Failed to send: {}", e),
        }
        print!("> ");
        let _ = io::stdout().flush();
    }
}

async fn print_bots(config: &config::SharedConfig, active_user: &Arc<Mutex<String>>) {
    println!("Logged in bots:");
    let cfg = config.lock().await;
    let current = active_user.lock().await.clone();
    let mut i = 1;
    for (bot_id, user) in &cfg.bots {
        let mark = if bot_id == &current { "*" } else { " " };
        println!(
            "  {}) [{}] BotID: {}  |  APIToken: {}",
            i, mark, bot_id, user.api_token
        );
        i += 1;
    }
}

async fn select_bot(config: &config::SharedConfig, active_user: &Arc<Mutex<String>>, idx: usize) {
    let cfg = config.lock().await;
    let mut i = 1;
    let mut found = false;
    for bot_id in cfg.bots.keys() {
        if i == idx {
            *active_user.lock().await = bot_id.clone();
            println!("Active bot changed to: {}", bot_id);
            found = true;
            break;
        }
        i += 1;
    }
    if !found {
        println!("Invalid bot index.");
    }
}

async fn delete_bot(
    config: &config::SharedConfig,
    active_user: &Arc<Mutex<String>>,
    config_path: &str,
    idx: usize,
) {
    let mut cfg = config.lock().await;
    let mut i = 1;
    let mut target_bot: Option<String> = None;
    for bot_id in cfg.bots.keys() {
        if i == idx {
            target_bot = Some(bot_id.clone());
            break;
        }
        i += 1;
    }

    if let Some(bot_id) = target_bot {
        cfg.bots.remove(&bot_id);
        let current = active_user.lock().await.clone();
        if current == bot_id {
            *active_user.lock().await = String::new();
        }
        println!("Bot deleted: {}", bot_id);
        drop(cfg);
        let _ = save_config(config, config_path).await;
    } else {
        println!("Invalid bot index.");
    }
}
