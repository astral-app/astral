use std::sync::mpsc::{Receiver, TryRecvError, channel};

use astral_core::app::exchange;
use astral_core::lua::host::http::{HttpRequest, HttpResponse};
use serde_json::Value;

use crate::simulator::{Simulator, request_of};

/// A request Discord makes that an addon may hold, followed without waiting for it.
pub struct Sending {
    request: HttpRequest,
    decision: Receiver<exchange::Decision>,
    outcome: Option<Option<HttpResponse>>,
}

impl Sending {
    pub fn outcome(&self) -> Option<&Option<HttpResponse>> {
        self.outcome.as_ref()
    }
}

impl Simulator {
    pub fn start_request(method: &str, route: &str, body: &Value) -> Sending {
        let request = request_of(method, route, body);
        let asked = request.clone();
        let (decided, decision) = channel();
        std::thread::spawn(move || {
            let _ = decided.send(exchange::begin_request(asked, exchange::EVERY_STAGE));
        });

        Sending {
            request,
            decision,
            outcome: None,
        }
    }

    pub fn check_on(&mut self, sending: &mut Sending) {
        if sending.outcome.is_some() {
            return;
        }

        match sending.decision.try_recv() {
            Ok(decision) => {
                sending.outcome = Some(self.carry_out(sending.request.clone(), decision));
            }
            Err(TryRecvError::Disconnected) => sending.outcome = Some(None),
            Err(TryRecvError::Empty) => {}
        }
    }
}
