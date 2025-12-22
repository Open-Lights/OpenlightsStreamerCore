use crate::audio_player::AudioPlayer;
use axum::{
    extract::State,
    response::Html
    ,
    Json, Router,
};
use hyper::server::conn::http1;
use hyper_util::rt::TokioIo;
use serde::{Deserialize, Serialize};
use std::{net::SocketAddr, sync::Arc};
use tokio::net::TcpListener;

#[derive(Clone)]
struct AppState {
    audio_player: Arc<AudioPlayer>,
}

#[derive(Serialize)]
struct SongInfo {
    title: String,
    volume: f32,
}

#[derive(Deserialize)]
struct VolumeUpdate {
    volume: f32,
}

pub fn start_web_server(player: Arc<AudioPlayer>) {
    let state = AppState {
        audio_player: player.clone(),
    };

    let app = Router::new()
        .route("/", axum::routing::get(index))
        .route("/api/volume", axum::routing::post(set_volume))
        .route("/api/play", axum::routing::post(play))
        .route("/api/pause", axum::routing::post(pause))
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], 8080));
    println!("Web server running on {}", addr);

    // Block main thread
    {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        rt.block_on(async move {
            let listener = TcpListener::bind(addr).await.unwrap();

            loop {
                let (stream, _) = listener.accept().await.unwrap();
                let svc = app.clone().into_make_service();
                let io = TokioIo::new(stream);

                tokio::spawn(async move {
                    if let Err(err) = http1::Builder::new()
                        .serve_connection(io, svc)
                        .await
                    {
                        eprintln!("Error serving connection: {:?}", err);
                    }
                });
            }
        });
    }
}

// Serve HTML file
async fn index() -> Html<&'static str> {
    Html(include_str!("static/index.html"))
}

// Set volume
async fn set_volume(State(mut state): State<AppState>, Json(payload): Json<VolumeUpdate>) -> &'static str {
    state.audio_player.set_volume(payload.volume);
    "ok"
}

// Play
async fn play(State(state): State<AppState>) -> &'static str {
    state.audio_player.play();
    "ok"
}

// Pause
async fn pause(State(state): State<AppState>) -> &'static str {
    state.audio_player.pause();
    "ok"
}