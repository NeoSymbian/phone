// SPDX-License-Identifier: GPL-3.0-only
//! D4: Phone as the owner of its data (protocol 1.20 owner work, docs neoui-shell/protocol.md "Owner work"). Settings
//! → Apps → Phone & Contacts measures the three apps' private folder (`C:\private\e0005001\`: the contacts book, the
//! quick replies) and clears the call log (`wire::scope::CALL_LOG`, MODEMD's CLEAR_LOG). The SMS live in MODEMD too;
//! clearing them is Messages' (it needs a MODEMD op to delete them all). Nothing is deleted before the claim; a report
//! the shell didn't take is sent again exactly as made ([`Unsent`]).

use crate::ctx::Ctx;
use alloc::vec;
use e32::dprintln;
use e32::fs::Fs;
use neoapp::App;
use neoui_proto::settings::kerr;
use neoui_proto::settings_app::owner::Unsent;
use neoui_proto::settings_app::wire::{
    self, DriveUsage, OwnerReport, capability, coverage, scope, state,
};

const KERR_NOT_FOUND: i32 = -1;
const KERR_PATH_NOT_FOUND: i32 = -12;
/// C:
const DRIVE_C: u8 = 2;

/// Tell the shell Phone measures its data and clears the call log (after every connect).
pub fn register(app: &App) {
    if let Err(e) = app.register_owner(capability::MEASURE | capability::CLEAR) {
        dprintln!("neophone: not an owner ({})", e);
    }
}

/// `AppEvent::OwnerWork` / `AppEvent::ClearTicket`: take `ticket`, do it, report.
pub fn work(ctx: &Ctx, ticket: u32, unsent: &mut Option<Unsent>) {
    if unsent.as_ref().is_some_and(|u| u.ticket == ticket) {
        return resend(&ctx.app, unsent);
    }
    resend(&ctx.app, unsent); // an older one first
    if unsent.is_some() {
        dprintln!("neophone: work {} waits: a report is still unsent", ticket);
        return;
    }
    let w = match ctx.app.claim_owner_work(ticket) {
        Ok(w) => w,
        Err(e) => {
            dprintln!("neophone: work {} not claimed ({})", ticket, e);
            return;
        }
    };
    let report = if w.work == wire::WORK_CLEAR {
        clear(ctx, w.scope)
    } else {
        measure(0)
    };
    dprintln!(
        "neophone: work {} state {} result {}",
        ticket,
        report.state,
        report.result
    );
    *unsent = Some(Unsent::new(ticket, report));
    resend(&ctx.app, unsent);
}

/// Send the report the shell didn't take yet, exactly as made (from the event loop's ticks too).
pub fn resend(app: &App, unsent: &mut Option<Unsent>) {
    if let Some(u) = unsent.take() {
        let r = app.finish_owner_work(u.ticket, &u.report);
        if let Err(e) = r {
            dprintln!("neophone: report {} not taken ({})", u.ticket, e);
        }
        *unsent = u.after(r);
    }
}

fn failed(e: i32) -> OwnerReport {
    OwnerReport {
        state: state::FAILED,
        result: e,
        coverage: coverage::FAILED,
        measured_utc: e32::time::utc_now().0,
        ..OwnerReport::default()
    }
}

/// The call log goes (every entry, any kind); then the folder is measured again.
fn clear(ctx: &Ctx, asked: u32) -> OwnerReport {
    if asked != scope::CALL_LOG {
        return failed(kerr::NOT_SUPPORTED);
    }
    let r = ctx.m.borrow_mut().modem.clear_log(0, 0);
    if r < 0 {
        return failed(r);
    }
    measure(scope::CALL_LOG)
}

/// The bytes in the private folder, as C:'s data.
fn measure(committed_scope: u32) -> OwnerReport {
    let bytes = Fs::connect().and_then(|fs| match fs.read_dir(phone_common::store::DIR) {
        Ok(list) => Ok(list.iter().map(|e| e.size).sum()),
        Err(KERR_NOT_FOUND | KERR_PATH_NOT_FOUND) => Ok(0),
        Err(e) => Err(e),
    });
    match bytes {
        Ok(n) => OwnerReport {
            state: state::COMMITTED,
            committed_scope,
            result: 0,
            coverage: coverage::COMPLETE,
            measured_utc: e32::time::utc_now().0,
            version: concat!("phone ", env!("CARGO_PKG_VERSION")).into(),
            drives: vec![DriveUsage {
                drive: DRIVE_C,
                data: Some(n),
                ..DriveUsage::default()
            }],
        },
        // the log is gone all the same: the clear committed, only its count is unknown
        Err(_) if committed_scope != 0 => OwnerReport {
            state: state::COMMITTED,
            committed_scope,
            coverage: coverage::FAILED,
            measured_utc: e32::time::utc_now().0,
            ..OwnerReport::default()
        },
        Err(e) => failed(e),
    }
}
