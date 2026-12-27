use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use astral_core::app::exchange;
use astral_core::lua::host::http::{self, HttpRequest, HttpResponse};
use serde_json::Value;

use crate::simulator::{Simulator, request_of};

/// How long a request may take to reach the addons, so that they see two of them in the order they were sent.
const LONGEST_START: Duration = Duration::from_millis(500);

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
        let before = http::requests_in_hand();
        let reached = Arc::new(AtomicBool::new(false));
        let is_through = Arc::clone(&reached);
        std::thread::spawn(move || {
            let answer = exchange::begin_request(asked, exchange::EVERY_STAGE);
            is_through.store(true, Ordering::Release);
            let _ = decided.send(answer);
        });
        let started = Instant::now();

        while !reached.load(Ordering::Acquire)
            && http::requests_in_hand() <= before
            && started.elapsed() < LONGEST_START
        {
            std::thread::sleep(Duration::from_micros(200));
        }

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
