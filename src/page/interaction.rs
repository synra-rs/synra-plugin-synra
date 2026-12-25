use super::Page;
use crate::exchange::Kind;
use synra_plugin_sdk::{
    devices::RosterError,
    views::{Interaction, ViewEffect, ViewError, ViewInput},
};

impl Page {
    pub fn interact(&mut self, event: Interaction) -> Result<ViewEffect, ViewError> {
        if event.id != self.id || event.request <= self.revision {
            return Err(ViewError::Stale);
        }
        if self.library.is_some() || (event.node, event.binding.as_str()) == (1000, "openFiles") {
            if !matches!(event.input, ViewInput::Press) {
                return Err(ViewError::Rejected);
            }
            self.revision = event.request;
            return self.library_action(event);
        }
        if self.mobile
            && (event.node, event.binding.as_str()) == (31, "cancelPull")
            && matches!(event.input, ViewInput::Press)
        {
            self.revision = event.request;
            self.pull.cancel()?;
            return Ok(ViewEffect::Refresh);
        }
        if self.mobile
            && self.devices.error() == Some(RosterError::Unavailable)
            && (event.node, event.binding.as_str()) == (29, "retryDevices")
            && matches!(event.input, ViewInput::Press)
        {
            self.revision = event.request;
            return Ok(ViewEffect::Refresh);
        }
        if !self.mobile || self.exchange.pending.is_some() {
            return Err(ViewError::Rejected);
        }
        if self.switching && !matches!(event.node, 10..=18) {
            return Err(ViewError::Rejected);
        }
        self.revision = event.request;

        if let (22, "pull", ViewInput::Attachment(handle)) =
            (event.node, event.binding.as_str(), &event.input)
        {
            let peer = self.devices.online().ok_or(ViewError::Stale)?;
            self.pull.start(handle, &peer.id)?;
            return Ok(ViewEffect::Refresh);
        }
        if let (23, "pickFile", ViewInput::Attachment(handle)) =
            (event.node, event.binding.as_str(), &event.input)
        {
            let peer = self.devices.online().ok_or(ViewError::Stale)?;
            self.files.send(handle, &peer.id)?;
            return Ok(ViewEffect::Refresh);
        }
        if !matches!(event.input, ViewInput::Press) {
            return Err(ViewError::Rejected);
        }
        match (event.node, event.binding.as_str(), self.devices.online()) {
            (10..=15, "select", _) if self.switching || self.devices.online().is_none() => {
                if self.devices.select((event.node - 10) as usize)? {
                    self.exchange.status = None;
                    self.last_text = None;
                    self.pull.clear_result();
                }
                self.switching = false;
            }
            (16, "prev", peer) if self.switching || peer.is_none() => self.devices.turn(false)?,
            (17, "next", peer) if self.switching || peer.is_none() => self.devices.turn(true)?,
            (5, "change", Some(_)) if !self.pull.active() => self.switching = true,
            (18, "cancelChange", Some(_)) if self.switching => self.switching = false,
            (20, "copy", Some(peer)) => {
                self.last_text = Some(Kind::Copy);
                self.exchange.start(&peer.id, Kind::Copy);
            }
            (25, "cancelFile", Some(peer)) => self.files.cancel(&peer.id)?,
            (27, "refreshFile", Some(_)) => {}
            (28, "forgetFile", Some(_)) => self.files.forget()?,
            (21, "send", Some(peer)) => {
                self.last_text = Some(Kind::Send);
                self.exchange.start(&peer.id, Kind::Send);
            }
            _ => return Err(ViewError::Rejected),
        }
        Ok(match &self.exchange.pending {
            Some(req) => ViewEffect::RefreshSchedule(vec![req.until, req.until + 34_000]),
            None => ViewEffect::Refresh,
        })
    }
}
