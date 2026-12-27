# Anh 7 - Windows helper (ASCII only: Windows PowerShell 5.1 reads scripts as ANSI).
# Long-lived child of anh7.exe. One JSON request per stdin line, one JSON reply per stdout line.
# When stdin closes (Anh 7 quit or crashed) the taskbar and work area are always restored.
param([int]$OwnPid = 0)
$ErrorActionPreference = 'Stop'
$utf8   = New-Object System.Text.UTF8Encoding($false)
$stdin  = New-Object System.IO.StreamReader([Console]::OpenStandardInput(), $utf8)
$stdout = New-Object System.IO.StreamWriter([Console]::OpenStandardOutput(), $utf8)
$stdout.AutoFlush = $true

Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32;

public static class A7
{
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }

    delegate bool EnumProc(IntPtr h, IntPtr l);

    [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc cb, IntPtr l);
    [DllImport("user32.dll")] static extern bool IsWindow(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint cmd);
    [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW")] static extern IntPtr GetWindowLongPtr64(IntPtr h, int i);
    [DllImport("user32.dll", EntryPoint = "GetWindowLongW")] static extern int GetWindowLong32(IntPtr h, int i);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int c);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool SystemParametersInfo(uint a, uint p, string pv, uint f);
    [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW", SetLastError = true)] static extern bool SystemParametersInfoRect(uint a, uint p, ref RECT r, uint f);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr h, uint msg, UIntPtr w, string l, uint flags, uint timeout, out UIntPtr res);
    [DllImport("user32.dll")] static extern int GetSystemMetrics(int i);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int attr, out int v, int size);
    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h, int attr, ref int v, int size);

    const string PERS   = @"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    const string DWM    = @"Software\Microsoft\Windows\DWM";
    const string ACCENT = @"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
    const string RUN    = @"Software\Microsoft\Windows\CurrentVersion\Run";

    // Neon purple #A855F7. COLORREF is 0x00BBGGRR; the registry accent values are 0xAABBGGRR.
    const int BORDER_COLORREF = 0x00F755A8;
    const int CAPTION_DARK    = 0x00371420;
    static readonly int ACCENT_ABGR = unchecked((int)0xFFF755A8);

    static IntPtr lastActive = IntPtr.Zero;
    static RECT savedArea;
    static bool areaSaved = false;
    static bool taskbarHidden = false;
    static readonly Dictionary<uint, string> exeCache = new Dictionary<uint, string>();
    static readonly Dictionary<string, string> iconCache = new Dictionary<string, string>();
    static readonly Dictionary<IntPtr, bool> skinned = new Dictionary<IntPtr, bool>();

    public static void Init() { try { SetProcessDPIAware(); } catch { } }

    public static string Esc(string s)
    {
        StringBuilder b = new StringBuilder("\"");
        if (s != null)
        {
            foreach (char c in s)
            {
                if (c == '"' || c == '\\') { b.Append('\\').Append(c); }
                else if (c < 0x20 || c > 0x7e) { b.Append("\\u").Append(((int)c).ToString("x4")); }
                else { b.Append(c); }
            }
        }
        return b.Append('"').ToString();
    }

    static long GetLong(IntPtr h, int index)
    {
        return IntPtr.Size == 8 ? GetWindowLongPtr64(h, index).ToInt64() : (long)GetWindowLong32(h, index);
    }

    // ---------- Taskbar + work area ----------
    public static void Taskbar(bool show)
    {
        int cmd = show ? 5 : 0;
        IntPtr h = FindWindow("Shell_TrayWnd", null);
        if (h != IntPtr.Zero) ShowWindow(h, cmd);
        IntPtr s = IntPtr.Zero;
        while ((s = FindWindowEx(IntPtr.Zero, s, "Shell_SecondaryTrayWnd", null)) != IntPtr.Zero) ShowWindow(s, cmd);
        taskbarHidden = !show;
    }

    // Windows brings the taskbar back by itself now and then; called from every poll.
    static void KeepTaskbarHidden()
    {
        if (!taskbarHidden) return;
        IntPtr h = FindWindow("Shell_TrayWnd", null);
        if (h != IntPtr.Zero && IsWindowVisible(h)) ShowWindow(h, 0);
    }

    public static void ReserveBottom(int px)
    {
        RECT r = new RECT();
        if (!areaSaved)
        {
            SystemParametersInfoRect(0x30, 0, ref r, 0);
            savedArea = r;
            areaSaved = true;
        }
        r.Left = 0; r.Top = 0;
        r.Right = GetSystemMetrics(0);
        r.Bottom = GetSystemMetrics(1) - px;
        SystemParametersInfoRect(0x2F, 0, ref r, 2);
    }

    public static void RestoreArea()
    {
        if (!areaSaved) return;
        RECT r = savedArea;
        SystemParametersInfoRect(0x2F, 0, ref r, 2);
        areaSaved = false;
    }

    // ---------- Open windows (for the Dock) ----------
    static string ExeOf(uint pid)
    {
        string v;
        if (exeCache.TryGetValue(pid, out v)) return v;
        v = "";
        try { v = Process.GetProcessById((int)pid).MainModule.FileName; } catch { }
        exeCache[pid] = v;
        return v;
    }

    public static string Windows(int ownPid, bool skin, bool dark)
    {
        KeepTaskbarHidden();
        List<string> items = new List<string>();
        IntPtr fg = GetForegroundWindow();
        if (fg != IntPtr.Zero)
        {
            uint fgPid;
            GetWindowThreadProcessId(fg, out fgPid);
            if (fgPid != (uint)ownPid) lastActive = fg;
        }
        EnumWindows(delegate(IntPtr h, IntPtr l)
        {
            if (!IsWindowVisible(h)) return true;
            if (GetWindow(h, 4) != IntPtr.Zero) return true;
            if ((GetLong(h, -20) & 0x80L) != 0) return true;
            int cloaked = 0;
            DwmGetWindowAttribute(h, 14, out cloaked, 4);
            if (cloaked != 0) return true;
            StringBuilder t = new StringBuilder(512);
            if (GetWindowText(h, t, 512) == 0) return true;
            uint pid;
            GetWindowThreadProcessId(h, out pid);
            if (pid == (uint)ownPid) return true;
            StringBuilder c = new StringBuilder(256);
            GetClassName(h, c, 256);
            string cls = c.ToString();
            if (cls == "Progman" || cls == "WorkerW" || cls == "Shell_TrayWnd" || cls == "Shell_SecondaryTrayWnd") return true;
            if (skin && cls == "CabinetWClass") Skin(h, dark);
            items.Add("{\"id\":\"" + h.ToInt64() + "\",\"title\":" + Esc(t.ToString())
                + ",\"exe\":" + Esc(ExeOf(pid))
                + ",\"active\":" + (h == lastActive ? "true" : "false")
                + ",\"min\":" + (IsIconic(h) ? "true" : "false") + "}");
            return true;
        }, IntPtr.Zero);
        return "[" + string.Join(",", items.ToArray()) + "]";
    }

    public static void Activate(long id, bool toggle)
    {
        IntPtr h = new IntPtr(id);
        if (!IsWindow(h)) return;
        if (toggle && !IsIconic(h) && h == lastActive)
        {
            ShowWindow(h, 6);
            lastActive = IntPtr.Zero;
            return;
        }
        if (IsIconic(h)) ShowWindow(h, 9);
        // A tap on Alt lets a background process take the foreground.
        keybd_event(0x12, 0, 0, UIntPtr.Zero);
        keybd_event(0x12, 0, 2, UIntPtr.Zero);
        SetForegroundWindow(h);
        lastActive = h;
    }

    // ---------- Real Explorer windows: DWM attributes only, no injection ----------
    static void Skin(IntPtr h, bool dark)
    {
        if (skinned.ContainsKey(h)) return;
        skinned[h] = true;
        int v = dark ? 1 : 0;        DwmSetWindowAttribute(h, 20, ref v, 4);   // dark title bar
        v = 2;                       DwmSetWindowAttribute(h, 33, ref v, 4);   // round corners
        v = BORDER_COLORREF;         DwmSetWindowAttribute(h, 34, ref v, 4);   // neon border
        if (dark) { v = CAPTION_DARK; DwmSetWindowAttribute(h, 35, ref v, 4); } // caption colour
        v = 3;                       DwmSetWindowAttribute(h, 38, ref v, 4);   // acrylic backdrop (Win11 22H2+)
    }

    public static void Unskin()
    {
        foreach (IntPtr h in skinned.Keys)
        {
            if (!IsWindow(h)) continue;
            int v = unchecked((int)0xFFFFFFFF);
            DwmSetWindowAttribute(h, 34, ref v, 4);
            DwmSetWindowAttribute(h, 35, ref v, 4);
            v = 0;
            DwmSetWindowAttribute(h, 38, ref v, 4);
            DwmSetWindowAttribute(h, 33, ref v, 4);
        }
        skinned.Clear();
    }

    public static void ResetSkin() { skinned.Clear(); }

    // ---------- Icons ----------
    public static string IconOf(string path)
    {
        string v;
        if (iconCache.TryGetValue(path, out v)) return v;
        v = "";
        try
        {
            using (Icon ic = Icon.ExtractAssociatedIcon(path))
            using (Bitmap bmp = ic.ToBitmap())
            using (MemoryStream ms = new MemoryStream())
            {
                bmp.Save(ms, ImageFormat.Png);
                v = Convert.ToBase64String(ms.ToArray());
            }
        }
        catch { }
        iconCache[path] = v;
        return v;
    }

    // ---------- Theme: wallpaper, dark mode, accent ----------
    static string RegStr(string key, string name)
    {
        using (RegistryKey k = Registry.CurrentUser.OpenSubKey(key))
        {
            if (k == null) return "";
            object o = k.GetValue(name);
            return o == null ? "" : Convert.ToString(o);
        }
    }

    // value "" means "the value did not exist": delete it again on restore.
    static void RegDw(string key, string name, string value)
    {
        using (RegistryKey k = Registry.CurrentUser.CreateSubKey(key))
        {
            if (string.IsNullOrEmpty(value)) { k.DeleteValue(name, false); }
            else { k.SetValue(name, int.Parse(value), RegistryValueKind.DWord); }
        }
    }

    static void Broadcast()
    {
        UIntPtr res;
        SendMessageTimeout(new IntPtr(0xffff), 0x1A, UIntPtr.Zero, "ImmersiveColorSet", 2, 300, out res);
    }

    public static string Backup()
    {
        return "{\"wallpaper\":" + Esc(RegStr(@"Control Panel\Desktop", "WallPaper"))
            + ",\"apps_light\":" + Esc(RegStr(PERS, "AppsUseLightTheme"))
            + ",\"system_light\":" + Esc(RegStr(PERS, "SystemUsesLightTheme"))
            + ",\"transparency\":" + Esc(RegStr(PERS, "EnableTransparency"))
            + ",\"prevalence\":" + Esc(RegStr(DWM, "ColorPrevalence"))
            + ",\"accent\":" + Esc(RegStr(DWM, "AccentColor"))
            + ",\"accent_menu\":" + Esc(RegStr(ACCENT, "AccentColorMenu"))
            + ",\"start_menu\":" + Esc(RegStr(ACCENT, "StartColorMenu")) + "}";
    }

    public static bool SetWallpaper(string path)
    {
        return SystemParametersInfo(0x14, 0, path, 3);
    }

    public static void ApplyTheme(bool dark, bool accent)
    {
        string light = dark ? "0" : "1";
        RegDw(PERS, "AppsUseLightTheme", light);
        RegDw(PERS, "SystemUsesLightTheme", light);
        RegDw(PERS, "EnableTransparency", "1");
        if (accent)
        {
            string a = ACCENT_ABGR.ToString();
            RegDw(DWM, "AccentColor", a);
            RegDw(DWM, "ColorPrevalence", "1");
            RegDw(ACCENT, "AccentColorMenu", a);
            RegDw(ACCENT, "StartColorMenu", a);
        }
        Broadcast();
    }

    public static void RestoreTheme(string wallpaper, string appsLight, string systemLight, string transparency,
        string prevalence, string accent, string accentMenu, string startMenu)
    {
        RegDw(PERS, "AppsUseLightTheme", appsLight);
        RegDw(PERS, "SystemUsesLightTheme", systemLight);
        RegDw(PERS, "EnableTransparency", transparency);
        RegDw(DWM, "ColorPrevalence", prevalence);
        RegDw(DWM, "AccentColor", accent);
        RegDw(ACCENT, "AccentColorMenu", accentMenu);
        RegDw(ACCENT, "StartColorMenu", startMenu);
        if (!string.IsNullOrEmpty(wallpaper)) SetWallpaper(wallpaper);
        Broadcast();
    }

    public static void Autostart(bool enable, string exe)
    {
        using (RegistryKey k = Registry.CurrentUser.CreateSubKey(RUN))
        {
            if (enable) { k.SetValue("Anh7", "\"" + exe + "\""); }
            else { k.DeleteValue("Anh7", false); }
        }
    }
}
'@

function Get-StartApps7 {
    $sh = New-Object -ComObject WScript.Shell
    $dirs = @(
        (Join-Path $env:ProgramData 'Microsoft\Windows\Start Menu\Programs'),
        (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs')
    )
    $seen = @{}
    $items = New-Object 'System.Collections.Generic.List[string]'
    foreach ($d in $dirs) {
        if (-not (Test-Path -LiteralPath $d)) { continue }
        $links = Get-ChildItem -LiteralPath $d -Recurse -Filter '*.lnk' -ErrorAction SilentlyContinue
        foreach ($f in $links) {
            $name = $f.BaseName
            if ($seen.ContainsKey($name)) { continue }
            if ($name -match '(?i)uninstall|readme|help|website') { continue }
            $seen[$name] = 1
            $target = ''
            try { $target = $sh.CreateShortcut($f.FullName).TargetPath } catch { }
            $iconSrc = $f.FullName
            if ($target -and (Test-Path -LiteralPath $target -PathType Leaf)) { $iconSrc = $target }
            $items.Add('{"name":' + [A7]::Esc($name) + ',"path":' + [A7]::Esc($f.FullName) + ',"icon":' + [A7]::Esc($iconSrc) + '}')
        }
    }
    '[' + ($items -join ',') + ']'
}

[A7]::Init()
$run = $true
try {
    while ($run) {
        $line = $stdin.ReadLine()
        if ($null -eq $line) { break }
        if ($line.Trim() -eq '') { continue }
        $res = '{"ok":true}'
        try {
            $req = $line | ConvertFrom-Json
            switch ($req.cmd) {
                'ping'      { }
                'windows'   { $res = '{"ok":true,"data":' + [A7]::Windows($OwnPid, [bool]$req.skin, [bool]$req.dark) + '}' }
                'activate'  { [A7]::Activate([long]$req.id, [bool]$req.toggle) }
                'icon'      { $res = '{"ok":true,"data":' + [A7]::Esc([A7]::IconOf([string]$req.path)) + '}' }
                'apps'      { $res = '{"ok":true,"data":' + (Get-StartApps7) + '}' }
                'backup'    { $res = '{"ok":true,"data":' + [A7]::Backup() + '}' }
                'wallpaper' { if (-not [A7]::SetWallpaper([string]$req.path)) { throw 'SystemParametersInfo failed' } }
                'theme'     { [A7]::ApplyTheme([bool]$req.dark, [bool]$req.accent); [A7]::ResetSkin() }
                'restore'   {
                    $b = $req.backup
                    [A7]::Unskin()
                    [A7]::RestoreTheme([string]$b.wallpaper, [string]$b.apps_light, [string]$b.system_light,
                        [string]$b.transparency, [string]$b.prevalence, [string]$b.accent,
                        [string]$b.accent_menu, [string]$b.start_menu)
                }
                'unskin'    { [A7]::Unskin() }
                'taskbar'   {
                    if ([bool]$req.hide) { [A7]::Taskbar($false); [A7]::ReserveBottom([int]$req.reserve) }
                    else { [A7]::Taskbar($true); [A7]::RestoreArea() }
                }
                'autostart' { [A7]::Autostart([bool]$req.enable, [string]$req.exe) }
                'quit'      { $run = $false }
                default     { throw ('unknown cmd: ' + $req.cmd) }
            }
        } catch {
            $res = '{"ok":false,"error":' + [A7]::Esc($_.Exception.Message) + '}'
        }
        $stdout.WriteLine($res)
    }
} finally {
    try { [A7]::Taskbar($true); [A7]::RestoreArea() } catch { }
}
