use std::{
    collections::HashMap,
    io::{BufReader, Read},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
    u8,
};

use axum::extract::State;
use rovo::{
    Router, aide::openapi::OpenApi, axum::IntoApiResponse, response::Json, routing::get, rovo,
    schemars::JsonSchema,
};
use serde::Serialize;

#[tokio::main]
async fn main() {
    let mut api = OpenApi::default();

    api.info.title = "Bad Apple API".to_owned();
    api.info.description = Some("I'd say I'm sorry about this but I'm really not.".to_owned());
    api.info.version = "woof".to_owned();

    let bafile = Arc::new(load_binary());

    let app = Router::new()
        .route("/frame", get(get_frame))
        .with_oas_route(api, "/openapi")
        .with_swagger("/")
        .with_state(bafile)
        .finish();

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();

    axum::serve(listener, app).await.unwrap();
}

/// Fetch the current frame state
///
/// Fetch the pixels that are turned on on the current frame as if badapple was playing on repeat since UNIX Epoch.
///
/// # Responses
///
/// 200: Json<FrameResponse> - Frame data
///
#[rovo]
async fn get_frame(State(bafile): State<Arc<BaFile>>) -> impl IntoApiResponse {
    let loop_duration_millis = bafile.frame_count * (1000 / bafile.framerate);
    let millis_since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let elapsed_millis = millis_since_epoch % loop_duration_millis as u128;
    let frame_number = elapsed_millis / (1000 / bafile.framerate) as u128;

    let frame = &bafile.frames[frame_number as usize];
    let mut frame_points = Vec::new();

    for pixel in frame {
        if pixel.2 != 0 {
            frame_points.push(vec![pixel.0 as i32, bafile.height - pixel.1 as i32]);
        }
    }

    Json(FrameResponse {
        width: bafile.width,
        height: bafile.height,
        frame_number: frame_number as i32,
        data: frame_points,
    })
}

#[derive(Serialize, JsonSchema)]
struct FrameResponse {
    width: i32,
    height: i32,
    frame_number: i32,
    /// Array of positions ([[x, y], ... [x, y]]) that should be on.
    data: Vec<Vec<i32>>,
}

fn load_binary() -> BaFile {
    let bin = include_bytes!("../assets/badapple32.ba");

    let mut reader = Reader::new(bin);

    let height = reader.read_u8();
    let width = reader.read_u8();
    let framerate = reader.read_u8();
    let frame_count = reader.read_u32();

    let mut frames: Vec<Vec<(u32, u32, u8)>> = vec![];

    for _ in 0..frame_count {
        let mut frame_data = Vec::new();

        let mut x = 0;
        let mut y = 0;

        let section_count = reader.read_u16();

        for _ in 0..section_count {
            let color = reader.read_u8();
            let pixel_count = reader.read_u16();

            for _ in 0..pixel_count {
                frame_data.push((x as u32, y as u32, color));

                x += 1;
                if x >= width {
                    y += 1;
                    x = 0;
                }
            }
        }

        frames.push(frame_data);
    }

    BaFile {
        width: width as i32,
        height: height as i32,
        framerate: framerate as i32,
        frame_count: frame_count as i32,
        frames: frames,
    }
}

struct BaFile {
    width: i32,
    height: i32,
    framerate: i32,
    frame_count: i32,
    frames: Vec<Vec<(u32, u32, u8)>>,
}
pub struct Reader<'a> {
    pointer: usize,
    source: &'a [u8],
}

impl<'a> Reader<'a> {
    pub fn new(source: &'a [u8]) -> Self {
        Self { pointer: 0, source }
    }

    pub fn read_u8(&mut self) -> u8 {
        let res = self.source[self.pointer];
        self.pointer += 1;
        res
    }

    pub fn read_u16(&mut self) -> u16 {
        let mut bytes = [0u8; 2];
        let end = self.pointer + 2;
        bytes.clone_from_slice(&self.source[self.pointer..end]);
        self.pointer = end;
        u16::from_le_bytes(bytes)
    }

    pub fn read_u32(&mut self) -> u32 {
        let mut bytes = [0u8; 4];
        let end = self.pointer + 4;
        bytes.clone_from_slice(&self.source[self.pointer..end]);
        self.pointer = end;
        u32::from_le_bytes(bytes)
    }
}
