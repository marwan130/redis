mod resp;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;

const MAX_CONNECTIONS: usize = 1000;

struct DbEntry {
    value: String,
    expires_at: Option<Instant>,
}

#[tokio::main]
async fn main() {
    let listener = TcpListener::bind("127.0.0.1:6379").await.unwrap();
    let connection_limit = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let db = Arc::new(Mutex::new(HashMap::<String, DbEntry>::new()));

    loop {
        let permit = connection_limit.clone().acquire_owned().await.unwrap();
        match listener.accept().await {
            Ok((mut stream, _addr)) => {
                let db = Arc::clone(&db);
                tokio::spawn(async move {
                    let mut buf = [0; 512];
                    loop {
                        match stream.read(&mut buf).await {
                            Ok(0) => break,
                            Ok(n) => {
                                let data = &buf[..n];
                                if let Some(args) = resp::parse_to_args(data) {
                                    let command = args[0].to_uppercase();
                                    if command == "PING" {
                                        if stream.write_all(b"+PONG\r\n").await.is_err() {
                                            break;
                                        }
                                    } else if command == "ECHO" && args.len() > 1 {
                                        let response =
                                            format!("${}\r\n{}\r\n", args[1].len(), args[1]);
                                        if stream.write_all(response.as_bytes()).await.is_err() {
                                            break;
                                        }
                                    } else if command == "SET" && args.len() > 2 {
                                        let key = args[1].clone();
                                        let val = args[2].clone();
                                        let mut expires_at = None;
                                        if args.len() > 4 {
                                            let exp_type = args[3].to_uppercase();
                                            if exp_type == "PX" {
                                                expires_at =
                                                    args[4].parse::<u64>().ok().map(|ms| {
                                                        Instant::now() + Duration::from_millis(ms)
                                                    });
                                            } else if exp_type == "EX" {
                                                expires_at =
                                                    args[4].parse::<u64>().ok().map(|secs| {
                                                        Instant::now() + Duration::from_secs(secs)
                                                    });
                                            }
                                        }
                                        db.lock().unwrap().insert(
                                            key,
                                            DbEntry {
                                                value: val,
                                                expires_at,
                                            },
                                        );
                                        if stream.write_all(b"+OK\r\n").await.is_err() {
                                            break;
                                        }
                                    } else if command == "GET" && args.len() > 1 {
                                        let key = &args[1];
                                        let response_str = {
                                            let mut db_guard = db.lock().unwrap();
                                            let response = match db_guard.get(key) {
                                                Some(entry) => {
                                                    if let Some(exp) = entry.expires_at {
                                                        if Instant::now() >= exp {
                                                            None
                                                        } else {
                                                            Some(entry.value.clone())
                                                        }
                                                    } else {
                                                        Some(entry.value.clone())
                                                    }
                                                }
                                                None => None,
                                            };
                                            match response {
                                                Some(val) => {
                                                    format!("${}\r\n{}\r\n", val.len(), val)
                                                }
                                                None => {
                                                    db_guard.remove(key);
                                                    "$-1\r\n".to_string()
                                                }
                                            }
                                        };
                                        if stream.write_all(response_str.as_bytes()).await.is_err()
                                        {
                                            break;
                                        }
                                    }
                                }
                            }
                            Err(_) => break,
                        }
                    }
                    drop(permit);
                });
            }
            Err(_) => {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }
    }
}
