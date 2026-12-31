use std::sync::mpsc::{Receiver, TryRecvError, channel};

use astral_core::app::exchange::{self, Decision};
use astral_core::lua::host::http::{HttpRequest, HttpResponse};
use serde_json::Value;

use super::{Simulator, request_of};

type Decided = Box<dyn FnOnce(&mut Simulator, Decision) + Send>;

/// A request Discord makes that an addon still holds.
pub(super) struct HeldRequest {
    decision: Receiver<Decision>,
    decided: Decided,
}

impl Simulator {
    /// Makes a request as Discord does. `answered` is called at once, or later when an addon holds the request.
    pub fn request_then(
        &mut self,
        method: &str,
        route: &str,
        body: &Value,
        answered: impl FnOnce(&mut Simulator, Option<HttpResponse>) + Send + 'static,
    ) {
        let request = request_of(method, route, body);

        self.decide_then(request.clone(), move |simulator, decision| {
            let answer = simulator.carry_out(request, decision);
            answered(simulator, answer);
        });
    }

    /// The answer to a request, or nothing when it failed or an addon still holds it.
    pub fn discord_request(
        &mut self,
        method: &str,
        route: &str,
        body: &Value,
    ) -> Option<HttpResponse> {
        let (tell, told) = channel();

        self.request_then(method, route, body, move |_, answer| {
            let _ = tell.send(answer);
        });

        told.try_recv().ok().flatten()
    }

    pub(super) fn decide_then(
        &mut self,
        request: HttpRequest,
        decided: impl FnOnce(&mut Simulator, Decision) + Send + 'static,
    ) {
        let (tell, decision) = channel();

        exchange::begin_request_then(request, exchange::EVERY_STAGE, move |decision| {
            let _ = tell.send(decision);
        });

        if let Ok(decision) = decision.try_recv() {
            decided(self, decision);
            return;
        }

        self.held.push(HeldRequest {
            decision,
            decided: Box::new(decided),
        });
    }

    /// Carries out the requests that no addon holds any more.
    pub(super) fn let_go(&mut self) {
        let mut still_held = Vec::new();

        for held in std::mem::take(&mut self.held) {
            match held.decision.try_recv() {
                Ok(decision) => {
                    self.stale = true;
                    (held.decided)(self, decision);
                }
                Err(TryRecvError::Empty) => still_held.push(held),
                Err(TryRecvError::Disconnected) => {}
            }
        }

        still_held.append(&mut self.held);
        self.held = still_held;
    }
}
