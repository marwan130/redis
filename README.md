# Redis 

An implementation of [Redis](https://redis.io/) written in Rust.

## Overview

This project is a rebuild of the Redis in-memory data store. The goal is to understand how Redis works under the hood, including its network protocol, event loop, and core commands.

## Features

- TCP server listening for client connections
- RESP (Redis Serialization Protocol) parsing
- `PING` command
- `SET` / `GET` commands

## Running Locally

Make sure you have [Rust](https://www.rust-lang.org/tools/install) installed (`cargo 1.96+`).

```sh
cargo build
cargo run
```

## Project Structure

```
src/
└── main.rs   # Entry point and server logic
```

## Tech Stack

- **Language**: Rust
- **Protocol**: RESP (Redis Serialization Protocol)
