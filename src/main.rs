mod resp;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;

const MAX_CONNECTIONS: usize = 1000;

#[tokio::main]
async fn main() {
    let listener = TcpListener::bind("127.0.0.1:6379").await.unwrap();
    let connection_limit = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let db = Arc::new(Mutex::new(HashMap::<String, String>::new()));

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
                                        db.lock().unwrap().insert(key, val);
                                        if stream.write_all(b"+OK\r\n").await.is_err() {
                                            break;
                                        }
                                    } else if command == "GET" && args.len() > 1 {
                                        let key = &args[1];
                                        let response = match db.lock().unwrap().get(key) {
                                            Some(val) => format!("${}\r\n{}\r\n", val.len(), val),
                                            None => "$-1\r\n".to_string(),
                                        };
                                        if stream.write_all(response.as_bytes()).await.is_err() {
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
