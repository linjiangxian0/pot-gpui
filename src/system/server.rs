use log::{info, warn};
use std::thread;
use tiny_http::{Header, Request, Response, Server};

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
            // Handle each request concurrently so a stalled keep-alive socket
            // can never block subsequent SnipDo triggers.
            thread::spawn(move || {
                handle_request(request);
            });
        }
    });
}

fn close_response(body: &str, status: u16) -> Response<std::io::Cursor<Vec<u8>>> {
    let mut resp = Response::from_string(body).with_status_code(status);
    if let Ok(hdr) = Header::from_bytes(&b"Connection"[..], &b"close"[..]) {
        resp.add_header(hdr);
    }
    resp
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
            let _ = request.respond(close_response("ok", 200));
        }
        "/selection_translate" => {
            emit(AppEvent::SelectionTranslate);
            let _ = request.respond(close_response("ok", 200));
        }
        "/input_translate" => {
            emit(AppEvent::InputTranslate);
            let _ = request.respond(close_response("ok", 200));
        }
        "/ocr_recognize" | "/ocr_recognize?screenshot=false" | "/ocr_recognize?screenshot=true" => {
            emit(AppEvent::OcrTranslate {
                translate_after: false,
            });
            let _ = request.respond(close_response("ok", 200));
        }
        "/ocr_translate" | "/ocr_translate?screenshot=false" | "/ocr_translate?screenshot=true" => {
            emit(AppEvent::OcrTranslate {
                translate_after: true,
            });
            let _ = request.respond(close_response("ok", 200));
        }
        "/config" => {
            emit(AppEvent::OpenConfig);
            let _ = request.respond(close_response("ok", 200));
        }
        _ => {
            warn!("Unknown HTTP route: {}", url);
            let _ = request.respond(close_response("not found", 404));
        }
    }
}
