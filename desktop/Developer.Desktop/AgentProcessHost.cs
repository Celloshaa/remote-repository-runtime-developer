using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;

namespace Developer.Desktop;

/// <summary>
/// Native runtime bootstrap owned by the visible Desktop product. The Agent is started when
/// Desktop opens and belongs to a Windows Job Object whose lifetime is the Desktop process.
/// Normal quit and abnormal Desktop termination therefore cannot leave a hidden Agent behind.
/// </summary>
public static class AgentProcessHost
{
    private const uint JobObjectLimitKillOnJobClose = 0x00002000;
    private const int JobObjectExtendedLimitInformationClass = 9;
    private static readonly object Gate = new();
    private static SafeFileHandle? _agentJob;
    private static Process? _agentProcess;

    public static void EnsureStarted(DesktopConfiguration configuration)
    {
        if (!File.Exists(configuration.RunnerExecutable))
            throw new InvalidOperationException("Developer Agent is not installed.");

        lock (Gate)
        {
            // Normalize any pre-P3 detached Agent only when its executable exactly matches the
            // resolver-authorized core.runner resource. No filename or package-root inference.
            DesktopLifecycle.ShutdownOwnedAgent(configuration);
            _agentProcess?.Dispose();
            _agentProcess = null;
            _agentJob?.Dispose();
            _agentJob = CreateDesktopOwnedJob();
            _agentProcess = StartOwned(
                _agentJob,
                configuration.RunnerExecutable,
                "serve",
                "--config-dir",
                configuration.ConfigDirectory);
        }

        // Sign-in startup, when selected, launches Developer.exe. The Agent has no independent
        // sign-in or self-restart authority.
    }

    public static async Task RestartOwnedAsync(DesktopConfiguration configuration)
    {
        Process? current;
        lock (Gate)
            current = _agentProcess;

        if (current is not null)
        {
            try
            {
                await current.WaitForExitAsync();
            }
            catch (InvalidOperationException)
            {
                // The process exited between the control acknowledgement and observation.
            }
        }

        EnsureStarted(configuration);
    }

    public static void ShutdownOwned(DesktopConfiguration configuration)
    {
        lock (Gate)
        {
            DesktopLifecycle.ShutdownOwnedAgent(configuration);
            _agentProcess?.Dispose();
            _agentProcess = null;
            _agentJob?.Dispose();
            _agentJob = null;
        }
    }

    private static Process StartOwned(
        SafeFileHandle job,
        string executable,
        params string[] arguments)
    {
        var start = new ProcessStartInfo
        {
            FileName = executable,
            UseShellExecute = false,
            CreateNoWindow = true,
            WindowStyle = ProcessWindowStyle.Hidden
        };
        foreach (var argument in arguments)
            start.ArgumentList.Add(argument);

        var process = Process.Start(start)
            ?? throw new InvalidOperationException($"Could not start {Path.GetFileName(executable)}.");

        if (!AssignProcessToJobObject(job, process.Handle))
        {
            var error = Marshal.GetLastWin32Error();
            try
            {
                process.Kill(entireProcessTree: true);
            }
            catch
            {
                // Preserve the assignment failure as the startup authority.
            }

            process.Dispose();
            throw new Win32Exception(error, "Could not attach Developer Agent to Desktop lifecycle.");
        }

        return process;
    }

    private static SafeFileHandle CreateDesktopOwnedJob()
    {
        var job = CreateJobObject(IntPtr.Zero, null);
        if (job.IsInvalid)
            throw new Win32Exception(Marshal.GetLastWin32Error(), "Could not create Developer Agent job.");

        var information = new JobObjectExtendedLimitInformation
        {
            BasicLimitInformation = new JobObjectBasicLimitInformation
            {
                LimitFlags = JobObjectLimitKillOnJobClose
            }
        };

        var size = Marshal.SizeOf<JobObjectExtendedLimitInformation>();
        var buffer = Marshal.AllocHGlobal(size);
        try
        {
            Marshal.StructureToPtr(information, buffer, false);
            if (!SetInformationJobObject(job, JobObjectExtendedLimitInformationClass, buffer, (uint)size))
            {
                var error = Marshal.GetLastWin32Error();
                job.Dispose();
                throw new Win32Exception(error, "Could not configure Developer Agent job.");
            }
        }
        finally
        {
            Marshal.FreeHGlobal(buffer);
        }

        return job;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct JobObjectBasicLimitInformation
    {
        public long PerProcessUserTimeLimit;
        public long PerJobUserTimeLimit;
        public uint LimitFlags;
        public UIntPtr MinimumWorkingSetSize;
        public UIntPtr MaximumWorkingSetSize;
        public uint ActiveProcessLimit;
        public UIntPtr Affinity;
        public uint PriorityClass;
        public uint SchedulingClass;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct IoCounters
    {
        public ulong ReadOperationCount;
        public ulong WriteOperationCount;
        public ulong OtherOperationCount;
        public ulong ReadTransferCount;
        public ulong WriteTransferCount;
        public ulong OtherTransferCount;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct JobObjectExtendedLimitInformation
    {
        public JobObjectBasicLimitInformation BasicLimitInformation;
        public IoCounters IoInfo;
        public UIntPtr ProcessMemoryLimit;
        public UIntPtr JobMemoryLimit;
        public UIntPtr PeakProcessMemoryUsed;
        public UIntPtr PeakJobMemoryUsed;
    }

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern SafeFileHandle CreateJobObject(IntPtr jobAttributes, string? name);

    [DllImport("kernel32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool SetInformationJobObject(
        SafeFileHandle job,
        int informationClass,
        IntPtr information,
        uint informationLength);

    [DllImport("kernel32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool AssignProcessToJobObject(SafeFileHandle job, IntPtr process);
}
