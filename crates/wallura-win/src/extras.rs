//! Desktop-Extras unter Windows: Medien (SMTC), Akku, Glas-Optik und
//! Fensterstile für Notch, Leiste und Widgets.
//!
//! Vorlagen: `wallura_media.py` (SMTC, Akku), `wallura_glass.py` (Acrylic,
//! Ecken, Region, kein Fokusklau).
//!
//! Auf anderen Systemen liefert jedes Modul einen ruhigen Rückfall
//! (`None`, `false`), damit der Workspace überall baut und testet.

use wallura_core::media::{BatteryState, MediaSnapshot};

#[cfg(windows)]
mod imp {
    use super::{BatteryState, MediaSnapshot};
    use std::time::{SystemTime, UNIX_EPOCH};

    use windows::core::Interface;
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession,
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };
    use windows::Storage::Streams::{DataReader, IInputStream};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWM_WINDOW_CORNER_PREFERENCE,
        DWMWCP_ROUND,
    };
    use windows::Win32::Graphics::Gdi::{
        CreateRoundRectRgn, SetWindowRgn,
    };
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    };


    // ---------------------------------------------------------------- Fenster
    //
    // `no_activate` steht bereits in `imp.rs` (Fokusklau, Alt+Tab) und wird
    // von dort weiterverwendet; hier nur die Glas-Optik.

    /// `round_corners` (wallura_glass.py:99-110): Windows-11-Rundung.
    pub fn glass_round_corners(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        let window = HWND(hwnd as *mut _);
        let value = DWM_WINDOW_CORNER_PREFERENCE(DWMWCP_ROUND.0);
        unsafe {
            let _ = DwmSetWindowAttribute(
                window,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &value as *const _ as *const _,
                std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
            );
        }
    }

    /// `round_region` (wallura_glass.py:112-125): Fenster per Region rund schneiden.
    pub fn glass_round_region(hwnd: isize, width: i32, height: i32, radius: i32) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius * 2, radius * 2);
            if !region.is_invalid() {
                let _ = SetWindowRgn(HWND(hwnd as *mut _), region, true);
            }
        }
    }

    /// Undokumentierte Acrylic-Schnittstelle (wallura_glass.py:87-96).
    #[repr(C)]
    struct AccentPolicy {
        state: i32,
        flags: i32,
        gradient_color: u32,
        animation_id: i32,
    }

    #[repr(C)]
    struct WindowCompositionAttribData {
        attribute: i32,
        data: *mut std::ffi::c_void,
        size_of_data: usize,
    }

    #[link(name = "user32")]
    extern "system" {
        fn SetWindowCompositionAttribute(
            hwnd: isize,
            data: *mut WindowCompositionAttribData,
        ) -> i32;
    }

    const WCA_ACCENT_POLICY: i32 = 19;
    const ACCENT_ENABLE_BLURBEHIND: i32 = 3;
    const ACCENT_ENABLE_ACRYLICBLURBEHIND: i32 = 4;
    const ACCENT_DISABLED: i32 = 0;

    fn set_accent(hwnd: isize, state: i32, tint: u32) -> bool {
        if hwnd == 0 {
            return false;
        }
        let mut policy = AccentPolicy {
            state,
            flags: 2,
            gradient_color: tint,
            animation_id: 0,
        };
        let mut data = WindowCompositionAttribData {
            attribute: WCA_ACCENT_POLICY,
            data: &mut policy as *mut _ as *mut std::ffi::c_void,
            size_of_data: std::mem::size_of::<AccentPolicy>(),
        };
        unsafe { SetWindowCompositionAttribute(hwnd, &mut data) != 0 }
    }

    /// Acrylic mit Rückfall auf Blur (wallura_glass.py:87-96).
    pub fn glass_acrylic(hwnd: isize, tint: u32) -> bool {
        if set_accent(hwnd, ACCENT_ENABLE_ACRYLICBLURBEHIND, tint) {
            return true;
        }
        set_accent(hwnd, ACCENT_ENABLE_BLURBEHIND, tint)
    }

    pub fn glass_off(hwnd: isize) {
        set_accent(hwnd, ACCENT_DISABLED, 0);
    }

    // ---------------------------------------------------------------- Medien

    fn session() -> Option<GlobalSystemMediaTransportControlsSession> {
        let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
            .ok()?
            .get()
            .ok()?;
        manager.GetCurrentSession().ok()
    }

    fn seconds(span: windows::Foundation::TimeSpan) -> f64 {
        (span.Duration.max(0) as f64) / 10_000_000.0
    }

    /// Ein Stand der Windows-Medienanzeige (wallura_media.py:203-262).
    pub fn media_snapshot() -> Option<MediaSnapshot> {
        let session = session()?;
        let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
        let title = props.Title().map(|value| value.to_string()).unwrap_or_default();
        let artist = props
            .Artist()
            .map(|value| value.to_string())
            .unwrap_or_default();
        let album = props
            .AlbumTitle()
            .map(|value| value.to_string())
            .unwrap_or_default();
        let app = session
            .SourceAppUserModelId()
            .map(|value| value.to_string())
            .unwrap_or_default();
        let app = app.split('!').next().unwrap_or("").to_string();
        let playing = session
            .GetPlaybackInfo()
            .ok()
            .map(|info| info.PlaybackStatus().ok())
            .flatten()
            .map(|status| status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
            .unwrap_or(false);

        let mut position = 0.0_f64;
        let mut duration = 0.0_f64;
        if let Ok(timeline) = session.GetTimelineProperties() {
            position = timeline.Position().map(seconds).unwrap_or(0.0);
            duration = timeline.EndTime().map(seconds).unwrap_or(0.0);
            if playing && duration > 0.0 {
                // 2.3.0 rechnet die Zeit seit `last_updated_time` dazu.
                if let Ok(updated) = timeline.LastUpdatedTime() {
                    const BETWEEN_1601_AND_1970: i64 = 116_444_736_000_000_000 / 10;
                    let updated_secs =
                        (updated.UniversalTime - BETWEEN_1601_AND_1970) as f64 / 10_000_000.0;
                    let now_secs = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|value| value.as_secs_f64())
                        .unwrap_or(updated_secs);
                    position += (now_secs - updated_secs).max(0.0);
                }
            }
            if duration > 0.0 {
                position = position.min(duration);
            }
        }

        Some(MediaSnapshot {
            active: !title.trim().is_empty(),
            title,
            artist,
            album,
            app,
            playing,
            position,
            duration,
            cover: read_cover(&props),
            stamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|value| value.as_secs_f64())
                .unwrap_or(0.0),
        })
    }

    /// Cover als Rohbytes (wallura_media.py:245-262): höchstens 8 MB.
    fn read_cover(
        props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
    ) -> Option<Vec<u8>> {
        let reference = props.Thumbnail().ok()?;
        let stream = reference.OpenReadAsync().ok()?.get().ok()?;
        let size = stream.Size().ok()? as u32;
        if size == 0 || size > 8_000_000 {
            return None;
        }
        let input: IInputStream = stream.cast().ok()?;
        let reader = DataReader::CreateDataReader(&input).ok()?;
        reader.LoadAsync(size).ok()?.get().ok()?;
        let mut buffer = vec![0u8; size as usize];
        reader.ReadBytes(&mut buffer).ok()?;
        Some(buffer)
    }

    /// Medientaste als Rückfall ohne SMTC (wallura_media.py:88-99).
    fn media_keys(action: &str) -> bool {
        let code = match action {
            "next" => 0xB0,
            "previous" => 0xB1,
            "stop" => 0xB2,
            _ => 0xB3,
        };
        unsafe {
            keybd_event(code, 0, KEYBD_EVENT_FLAGS(0), 0);
            keybd_event(code, 0, KEYEVENTF_KEYUP, 0);
        }
        true
    }

    /// `control` (wallura_media.py:268-283).
    pub fn media_control(action: &str) -> bool {
        if let Some(session) = session() {
            let result = match action {
                "next" => session.TrySkipNextAsync().ok().and_then(|op| op.get().ok()),
                "previous" => session
                    .TrySkipPreviousAsync()
                    .ok()
                    .and_then(|op| op.get().ok()),
                _ => session
                    .TryTogglePlayPauseAsync()
                    .ok()
                    .and_then(|op| op.get().ok()),
            };
            if result == Some(true) {
                return true;
            }
        }
        media_keys(action)
    }

    // ---------------------------------------------------------------- Akku

    const BATTERY_FLAG_NO_BATTERY: u8 = 128;
    const BATTERY_FLAG_UNKNOWN: u8 = 255;
    const BATTERY_PERCENT_UNKNOWN: u8 = 255;

    /// `battery_state` (wallura_media.py:298-330).
    pub fn battery_state() -> Option<BatteryState> {
        let mut status = SYSTEM_POWER_STATUS::default();
        if unsafe { GetSystemPowerStatus(&mut status) }.is_err() {
            return None;
        }
        if status.BatteryFlag == BATTERY_FLAG_NO_BATTERY || status.BatteryFlag == BATTERY_FLAG_UNKNOWN
        {
            return None;
        }
        let percent = if status.BatteryLifePercent == BATTERY_PERCENT_UNKNOWN {
            None
        } else {
            Some(i64::from(status.BatteryLifePercent.min(100)))
        };
        let minutes = if status.BatteryLifeTime == 0 || status.BatteryLifeTime == u32::MAX {
            None
        } else {
            Some(i64::from(status.BatteryLifeTime / 60))
        };
        if percent.is_none() && minutes.is_none() {
            return None;
        }
        Some(BatteryState {
            percent,
            charging: status.ACLineStatus == 1,
            minutes,
        })
    }

}

#[cfg(not(windows))]
mod imp {
    use super::{BatteryState, MediaSnapshot};

    pub fn glass_round_corners(_hwnd: isize) {}
    pub fn glass_round_region(_hwnd: isize, _width: i32, _height: i32, _radius: i32) {}
    pub fn glass_acrylic(_hwnd: isize, _tint: u32) -> bool {
        false
    }
    pub fn glass_off(_hwnd: isize) {}
    pub fn media_snapshot() -> Option<MediaSnapshot> {
        None
    }
    pub fn media_control(_action: &str) -> bool {
        false
    }
    pub fn battery_state() -> Option<BatteryState> {
        None
    }
}

pub use imp::*;

/// Eine der drei Tönungen aus `wallura_glass.py:66-68` (0xAABBGGRR).
pub const GLASS_TINT_DARK: u32 = 0xC0141119;
pub const GLASS_TINT_LIGHT: u32 = 0xB0F2F5F9;
pub const GLASS_TINT_ACCENT: u32 = 0xB02A1C0E;
