//! A site asks to use the camera, location and the like: our own prompt under the address bar instead of
//! WebView2's. The answer is kept per site in the profile, as other browsers do.
use crate::{app, take, App};
use serde_json::json;
use std::{cell::RefCell, collections::HashMap};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::core::Interface;

pub struct Ask { tab: u32, e: ICoreWebView2PermissionRequestedEventArgs, hold: ICoreWebView2Deferral }
#[derive(Default)]
pub struct Asks { open: RefCell<HashMap<u32, Ask>>, next: std::cell::Cell<u32> }

/// What the site wants, in plain words; None for things other browsers allow without asking.
fn words(k: COREWEBVIEW2_PERMISSION_KIND) -> Option<&'static str> {
    Some(match k {
        COREWEBVIEW2_PERMISSION_KIND_CAMERA => "use your camera",
        COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => "use your microphone",
        COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => "know your location",
        COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => "show notifications",
        COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ => "see what you copy",
        COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS => "download several files",
        COREWEBVIEW2_PERMISSION_KIND_FILE_READ_WRITE => "edit files on this PC",
        COREWEBVIEW2_PERMISSION_KIND_OTHER_SENSORS => "use motion sensors",
        COREWEBVIEW2_PERMISSION_KIND_MIDI_SYSTEM_EXCLUSIVE_MESSAGES => "control music devices",
        COREWEBVIEW2_PERMISSION_KIND_WINDOW_MANAGEMENT => "manage windows on your screens",
        COREWEBVIEW2_PERMISSION_KIND_LOCAL_FONTS => "use fonts on this PC",
        _ => return None,
    })
}

impl App {
    pub fn permission_requested(&self, tab: u32, e: ICoreWebView2PermissionRequestedEventArgs) -> windows::core::Result<()> {
        unsafe {
            let mut k = COREWEBVIEW2_PERMISSION_KIND::default();
            e.PermissionKind(&mut k)?;
            let Some(what) = words(k) else { return Ok(()) }; // autoplay and the like: WebView2 decides, as Chrome does
            let mut state = COREWEBVIEW2_PERMISSION_STATE::default();
            e.State(&mut state)?;
            if state != COREWEBVIEW2_PERMISSION_STATE_DEFAULT { return Ok(()); } // already answered for this site
            if let Ok(e3) = e.cast::<ICoreWebView2PermissionRequestedEventArgs3>() { let _ = e3.SetSavesInProfile(true); }
            let site = take(|p| e.Uri(p));
            let site = site.split("://").nth(1).unwrap_or(&site).split(['/', '?', '#']).next().unwrap_or("").trim_start_matches("www.").to_string();
            let hold = e.GetDeferral()?;
            let a = &self.asks;
            let id = a.next.replace(a.next.get() + 1);
            a.open.borrow_mut().insert(id, Ask { tab, e, hold });
            self.tell(json!({ "ask": { "id": id, "tab": tab, "site": site, "what": what } }));
            Ok(())
        }
    }
    /// `id:allow` or `id:block`, from our prompt.
    pub fn permission_answer(&self, value: &str) {
        let (id, ans) = value.split_once(':').unwrap_or((value, ""));
        let Ok(id) = id.parse::<u32>() else { return };
        let Some(a) = self.asks.open.borrow_mut().remove(&id) else { return };
        let state = match ans { "allow" => COREWEBVIEW2_PERMISSION_STATE_ALLOW, "block" => COREWEBVIEW2_PERMISSION_STATE_DENY, _ => COREWEBVIEW2_PERMISSION_STATE_DEFAULT };
        unsafe {
            // closing the prompt without answering decides nothing and remembers nothing
            if state == COREWEBVIEW2_PERMISSION_STATE_DEFAULT { if let Ok(e3) = a.e.cast::<ICoreWebView2PermissionRequestedEventArgs3>() { let _ = e3.SetSavesInProfile(false); } let _ = a.e.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY); }
            else { let _ = a.e.SetState(state); }
            let _ = a.hold.Complete();
        }
    }
    /// The tab went away or moved on: its questions are void.
    pub fn permission_drop(&self, tab: u32) {
        let gone: Vec<u32> = self.asks.open.borrow().iter().filter(|(_, a)| a.tab == tab).map(|(id, _)| *id).collect();
        for id in gone { self.permission_answer(&format!("{id}:")); self.tell(json!({ "unask": id })); }
    }
}

pub fn requested(tab: u32, e: ICoreWebView2PermissionRequestedEventArgs) -> windows::core::Result<()> {
    match app() { Some(a) => a.permission_requested(tab, e), None => Ok(()) }
}
