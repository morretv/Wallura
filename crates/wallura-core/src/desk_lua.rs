//! Live-Overlay für den eigenen Desktop – unverändert aus Wallura 2.3.0
//! (`DESK_LUA_BODY`, wallura.py:1644-1810). Nicht von Hand ändern: Der Text
//! wird von mpv als Lua-Skript geladen und zeichnet Uhr, Datum und Text.

pub const DESK_LUA_BODY: &str = r##"

-- osd-overlay erwartet eine Ganzzahl 0-63 als id, keine Zeichenkette
local OVL = 27
local function esc(s)
    return (s:gsub("\\", ""):gsub("{", "("):gsub("}", ")"))
end
local WEEK = {"Sonntag", "Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag"}
local MONTH = {"Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"}
-- Datum und Uhrzeit aus der Epoche berechnen: os.date liefert je nach mpv-Build
-- UTC oder Ortszeit. So gilt immer die Zeitzone des PCs (CFG.offset, in Sekunden).
local function civil(days)
    local z = days + 719468
    local era = math.floor(z / 146097)
    local doe = z - era * 146097
    local yoe = math.floor((doe - math.floor(doe / 1460) + math.floor(doe / 36524)
                            - math.floor(doe / 146096)) / 365)
    local y = yoe + era * 400
    local doy = doe - (365 * yoe + math.floor(yoe / 4) - math.floor(yoe / 100))
    local mp = math.floor((5 * doy + 2) / 153)
    local d = doy - math.floor((153 * mp + 2) / 5) + 1
    local m = mp + ((mp < 10) and 3 or -9)
    if m <= 2 then y = y + 1 end
    return y, m, d
end

local function local_parts()
    local ok, t = pcall(function()
        local secs = os.time() + (CFG.offset or 0)
        local days = math.floor(secs / 86400)
        local sod = secs - days * 86400
        local _, month, day = civil(days)
        return {hour = math.floor(sod / 3600), min = math.floor((sod % 3600) / 60),
                day = day, month = month, wday = ((days + 4) % 7) + 1, isdst = false}
    end)
    if ok and t then return t end
    return os.date("*t")
end

local function clock_text(t)
    if CFG.h24 ~= false then
        return string.format("%02d:%02d", t.hour, t.min)
    end
    local h = t.hour % 12
    if h == 0 then h = 12 end
    return string.format("%d:%02d %s", h, t.min, (t.hour < 12) and "AM" or "PM")
end

-- Day-Clock-Stile: Wochentag, Datum und Uhrzeit in drei Zeilen oder kompakt.
local function lua_clock_lines(t, sub)
    local out = {}
    local wd = WEEK[t.wday] or ""
    local day = string.format("%d. %s", t.day, MONTH[t.month] or "")
    local long = wd .. ", " .. day
    local style = CFG.style or "Gestapelt"
    if not CFG.clock and not CFG.date then
        return out
    end
    if not CFG.clock then
        out[#out + 1] = {long, sub, false}
        return out
    end
    if not CFG.date then
        out[#out + 1] = {clock_text(t), CFG.size, true}
        return out
    end
    if style == "Uhr groß" then
        out[#out + 1] = {clock_text(t), CFG.size, true}
        out[#out + 1] = {long, sub, false}
    elseif style == "Kompakt" then
        out[#out + 1] = {clock_text(t) .. "  ·  " .. long,
                         math.max(20, math.floor(CFG.size * 0.62)), true}
    elseif style == "Nur Uhrzeit" then
        out[#out + 1] = {clock_text(t), CFG.size, true}
    else
        out[#out + 1] = {wd, sub, false}
        out[#out + 1] = {day, math.floor(CFG.size * 0.44), true}
        out[#out + 1] = {clock_text(t), CFG.size, true}
    end
    return out
end

local function draw()
    local t = local_parts()
    local scale = CFG.h / 1080
    local sub = math.max(13, math.floor(CFG.size * 0.34))
    local lines = lua_clock_lines(t, sub)
    if CFG.text ~= "" then
        lines[#lines + 1] = {esc(CFG.text), sub, false}
    end
    if #lines == 0 then
        mp.command_native({name = "osd-overlay", id = OVL, format = "none"})
        return
    end
    local hs, total = {}, 0
    for i = 1, #lines do
        hs[i] = math.floor(lines[i][2] * scale * 1.3)
        total = total + hs[i]
    end
    local m = math.max(24, math.floor(math.min(CFG.w, CFG.h) * 0.06))
    local top = (CFG.pos == "tl" or CFG.pos == "tr")
    local x = m
    if CFG.pos == "br" or CFG.pos == "tr" then x = CFG.w - m end
    if CFG.pos == "bc" then x = math.floor(CFG.w / 2) end
    local events = {}
    for i = 1, #lines do
        local an
        if top then
            an = (CFG.pos == "tl" and 7) or (CFG.pos == "tr" and 9) or 8
        else
            an = (CFG.pos == "bl" and 1) or (CFG.pos == "br" and 3) or 2
        end
        local y
        if top then
            y = m
            for k = 1, i - 1 do y = y + hs[k] end
        else
            y = CFG.h - m
            for k = #lines, i + 1, -1 do y = y - hs[k] end
        end
        -- ass-events erwartet nur den ASS-Text (eine Zeile = ein Event),
        -- KEIN "Dialogue: ..."-Präfix - das würde als Text angezeigt.
        -- Sauberer Text: kein schwarzer Rand, kein Schatten, dafür die gewählte Schrift.
        events[#events + 1] = string.format(
            "{\\an%d\\pos(%d,%d)\\fs%d\\c&H%s&\\bord0\\shad0\\b%d\\fn%s}%s",
            an, x, y, math.floor(lines[i][2] * scale), CFG.color, lines[i][3] and 1 or 0,
            CFG.font, lines[i][1])
    end
    mp.command_native({name = "osd-overlay", id = OVL, format = "ass-events",
                       data = table.concat(events, "\n"), res_x = CFG.w, res_y = CFG.h})
end
local function safe_draw()
    local ok, err = pcall(draw)
    if not ok then mp.msg.error("Wallura-Uhr: " .. tostring(err)) end
end
safe_draw()
mp.add_periodic_timer(1.0, safe_draw)
mp.register_event("file-loaded", safe_draw)
"##;
