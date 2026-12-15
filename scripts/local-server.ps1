# Shared by scripts/measure.ps1 and scripts/scenario.ps1 (spec SKL): the island on a desktop of its
# own, and the local server of the fixed data set (app/examples/fixed_data).

# The island runs on a desktop of its own, never switched to: nothing shows on the user's screen.
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class HiddenDesktop {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct StartupInfo { public int cb; public string reserved; public string desktop; public string title; public int x, y, width, height, xChars, yChars, fill, flags; public short show, reserved2; public IntPtr reserved3, input, output, error; }
    [StructLayout(LayoutKind.Sequential)]
    struct ProcessInfo { public IntPtr process, thread; public int processId, threadId; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr CreateDesktopW(string name, IntPtr device, IntPtr mode, uint flags, uint access, IntPtr attributes);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool CreateProcessW(string application, System.Text.StringBuilder command, IntPtr processAttributes, IntPtr threadAttributes, bool inherit, uint flags, IntPtr environment, string directory, ref StartupInfo startup, out ProcessInfo info);
    [DllImport("kernel32.dll")]
    static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll")]
    static extern bool GetExitCodeProcess(IntPtr process, out uint code);
    const string Name = "NotchMeasure";
    static IntPtr desktop;
    // The island's process, opened while the handle of CreateProcessW is still held, so that an
    // island that quit at once can still be read, with its exit code (design D13).
    public static System.Diagnostics.Process Start(string exe, string arguments) {
        if (desktop == IntPtr.Zero) {
            // GENERIC_ALL; the handle stays open while the script runs.
            desktop = CreateDesktopW(Name, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
            if (desktop == IntPtr.Zero) throw new System.ComponentModel.Win32Exception();
        }
        var startup = new StartupInfo();
        startup.cb = Marshal.SizeOf(startup);
        startup.desktop = Name;
        ProcessInfo info;
        var command = new System.Text.StringBuilder("\"" + exe + "\" " + arguments);
        if (!CreateProcessW(exe, command, IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref startup, out info)) throw new System.ComponentModel.Win32Exception();
        try {
            var process = System.Diagnostics.Process.GetProcessById(info.processId);
            // Opens the process handle now: Process opens it only when first read.
            GC.KeepAlive(process.Handle);
            return process;
        } catch (ArgumentException) {
            // Already quit: GetProcessById no longer finds it, its exit code is read from the handle kept.
            uint code;
            GetExitCodeProcess(info.process, out code);
            throw new InvalidOperationException("notch.exe quit with exit code " + code);
        } finally {
            CloseHandle(info.thread);
            CloseHandle(info.process);
        }
    }
}

// The key of a local server that had to be killed (design D14).
public static class FixedDataKey {
    [DllImport("ncrypt.dll", CharSet = CharSet.Unicode)]
    static extern int NCryptOpenStorageProvider(out IntPtr provider, string name, int flags);
    [DllImport("ncrypt.dll", CharSet = CharSet.Unicode)]
    static extern int NCryptOpenKey(IntPtr provider, out IntPtr key, string name, int legacyKeySpec, int flags);
    [DllImport("ncrypt.dll")]
    static extern int NCryptDeleteKey(IntPtr key, int flags);
    [DllImport("ncrypt.dll")]
    static extern int NCryptFreeObject(IntPtr handle);
    const int AtKeyExchange = 1;
    const int Silent = 0x40;
    public static void Delete(int serverId) {
        IntPtr provider;
        if (NCryptOpenStorageProvider(out provider, "Microsoft Software Key Storage Provider", 0) != 0) return;
        IntPtr key;
        if (NCryptOpenKey(provider, out key, "NotchFixedData-" + serverId, AtKeyExchange, Silent) == 0) {
            // Frees the key handle as well.
            NCryptDeleteKey(key, Silent);
        }
        NCryptFreeObject(provider);
    }
}
'@

function Stop-Notch([System.Diagnostics.Process]$Process) {
    if ($Process -and -not $Process.HasExited) {
        Stop-Process -Id $Process.Id
        $Process.WaitForExit()
    }
}

function Invoke-Cargo([string[]]$Arguments) {
    & cargo @Arguments
    if ($LASTEXITCODE -ne 0) { throw "cargo $($Arguments -join ' ') failed" }
}

# The local server (app/examples/fixed_data), started with $Arguments: its process and port.
function Start-Server([string]$Path, [string[]]$Arguments) {
    $info = New-Object System.Diagnostics.ProcessStartInfo $Path, ($Arguments -join ' ')
    $info.UseShellExecute = $false
    $info.RedirectStandardInput = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $process = [System.Diagnostics.Process]::Start($info)
    # Read as it comes, so that the server never blocks on a full pipe.
    $output = $process.StandardError.ReadToEndAsync()
    $port = $process.StandardOutput.ReadLine()
    if (-not $port) { throw "The local server did not start: $($output.Result)" }
    return $process, [int]$port, $output
}

# The server's report, once its standard input is closed: what it answered and what it could not.
function Stop-Server($Server) {
    $process, $port, $output = $Server
    $process.StandardInput.Close()
    if (-not $process.WaitForExit(10000)) {
        # Killed before it could delete its key: deleted here, so that nothing is left (design D14).
        Stop-Process -Id $process.Id -Force
        $process.WaitForExit()
        [FixedDataKey]::Delete($process.Id)
    }
    return $output.Result
}
