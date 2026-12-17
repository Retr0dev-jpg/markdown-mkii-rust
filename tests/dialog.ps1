# Answers the file dialog of Windows opened by a process: writes the paths and confirms, or cancels without paths.
param([int]$ProcessId, [string]$Files = '')
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class Dialog {
    delegate bool Each(IntPtr window, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, Each each, IntPtr data);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder name, int size);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr dialog, int id);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr window, int message, IntPtr w, string l);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, int message, IntPtr w, IntPtr l);
    static string Class(IntPtr window) { var name = new StringBuilder(64); GetClassName(window, name, 64); return name.ToString(); }
    public static IntPtr Find(uint process) {
        var found = IntPtr.Zero;
        EnumWindows((w, _) => {
            uint owner; GetWindowThreadProcessId(w, out owner);
            if (owner == process && IsWindowVisible(w) && Class(w) == "#32770") found = w;
            return found == IntPtr.Zero;
        }, IntPtr.Zero);
        return found;
    }
    public static IntPtr Field(IntPtr dialog) {
        var found = IntPtr.Zero;
        EnumChildWindows(dialog, (w, _) => {
            if (IsWindowVisible(w) && Class(w) == "Edit") found = w;
            return found == IntPtr.Zero;
        }, IntPtr.Zero);
        return found;
    }
    public static void Write(IntPtr field, string text) { SendMessage(field, 0x000C, IntPtr.Zero, text); }
    public static void Press(IntPtr dialog, int id) { PostMessage(GetDlgItem(dialog, id), 0x00F5, IntPtr.Zero, IntPtr.Zero); }
}
'@
$dialog = [IntPtr]::Zero
for ($i = 0; $i -lt 100 -and $dialog -eq [IntPtr]::Zero; $i++) {
    Start-Sleep -Milliseconds 100
    $dialog = [Dialog]::Find($ProcessId)
}
if ($dialog -eq [IntPtr]::Zero) { throw 'No dialog' }
Start-Sleep -Milliseconds 400
if ($Files) {
    $field = [Dialog]::Field($dialog)
    if ($field -eq [IntPtr]::Zero) { throw 'No field' }
    [Dialog]::Write($field, $Files)
    Start-Sleep -Milliseconds 200
}
[Dialog]::Press($dialog, $(if ($Files) { 1 } else { 2 }))
for ($i = 0; $i -lt 50 -and [Dialog]::Find($ProcessId) -ne [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 100 }
if ([Dialog]::Find($ProcessId) -ne [IntPtr]::Zero) { throw 'The dialog did not close' }
