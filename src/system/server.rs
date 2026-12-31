use log::{info, warn};
use std::thread;
use tiny_http::{Request, Response, Server};

use crate::event::{emit, AppEvent};

/// Starts the local HTTP server fully compatible with SnipDo, PopClip, Quicker,
/// StarDict, and Pot external scripts on `127.0.0.1:<port>` (default 60828).
pub fn start_http_server(port: u16) {
    thread::spawn(move || {
        let addr = format!("127.0.0.1:{}", port);
        let server = match Server::http(&addr) {
            Ok(s) => {
                info!("SnipDo / Pot HTTP server listening on http://{}", addr);
                s
            }
            Err(err) => {
                warn!("Failed to start HTTP server on {}: {}", addr, err);
                return;
            }
        };

        for request in server.incoming_requests() {
            handle_request(request);
        }
    });
}

fn handle_request(mut request: Request) {
    let url = request.url().to_string();
    info!("HTTP request: {}", url);

    match url.as_str() {
        "/" | "/translate" => {
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);
            let text = body.trim().to_string();
            if !text.is_empty() {
                emit(AppEvent::TranslateText(text));
            } else {
                emit(AppEvent::InputTranslate);
            }
            let _ = request.respond(Response::from_string("ok"));
        }
        "/selection_translate" => {
            emit(AppEvent::SelectionTranslate);
            let _ = request.respond(Response::from_string("ok"));
        }
        "/input_translate" => {
            emit(AppEvent::InputTranslate);
            let _ = request.respond(Response::from_string("ok"));
        }
        "/ocr_recognize" | "/ocr_recognize?screenshot=false" | "/ocr_recognize?screenshot=true" => {
            emit(AppEvent::OcrTranslate {
                translate_after: false,
            });
            let _ = request.respond(Response::from_string("ok"));
        }
        "/ocr_translate" | "/ocr_translate?screenshot=false" | "/ocr_translate?screenshot=true" => {
            emit(AppEvent::OcrTranslate {
                translate_after: true,
            });
            let _ = request.respond(Response::from_string("ok"));
        }
        "/config" => {
            emit(AppEvent::OpenConfig);
            let _ = request.respond(Response::from_string("ok"));
        }
        _ => {
            warn!("Unknown HTTP route: {}", url);
            let _ = request.respond(Response::from_string("not found").with_status_code(404));
        }
    }
}
