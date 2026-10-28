using System.Buffers.Binary;
using System.IO.Pipes;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;

namespace Developer.Desktop;

public sealed class AgentControlClient
{
    private const int FrameLimit = 16 * 1024;
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.CamelCase
    };

    private readonly DesktopConfiguration _configuration;

    public AgentControlClient(DesktopConfiguration configuration)
    {
        _configuration = configuration;
    }

    public async Task<JsonElement> SendAsync(
        string action,
        JsonElement? network = null,
        JsonElement? remote = null,
        string? profileId = null,
        CancellationToken cancellationToken = default)
    {
        var tokenPath = Path.Combine(_configuration.ConfigDirectory, "agent-control.dpapi");
        if (!File.Exists(tokenPath))
            throw new InvalidOperationException("Developer Agent control token is unavailable. Start the Agent first.");

        var protectedToken = await File.ReadAllBytesAsync(tokenPath, cancellationToken);
        var token = Encoding.UTF8.GetString(Dpapi.Unprotect(protectedToken));
        var request = JsonSerializer.SerializeToUtf8Bytes(
            new ControlRequest(token, action, network, remote, profileId),
            JsonOptions);

        if (request.Length is <= 0 or > FrameLimit)
            throw new InvalidOperationException("Developer Agent control request is outside the allowed size.");

        using var pipe = new NamedPipeClientStream(
            ".",
            $"OpenAI.Developer.Agent.{_configuration.Slug}",
            PipeDirection.InOut,
            PipeOptions.Asynchronous);

        using var connectTimeout = CancellationTokenSource.CreateLinkedTokenSource(cancellationToken);
        connectTimeout.CancelAfter(TimeSpan.FromSeconds(2));
        await pipe.ConnectAsync(connectTimeout.Token);

        var header = new byte[4];
        BinaryPrimitives.WriteUInt32LittleEndian(header, checked((uint)request.Length));
        await pipe.WriteAsync(header, cancellationToken);
        await pipe.WriteAsync(request, cancellationToken);
        await pipe.FlushAsync(cancellationToken);

        await ReadExactlyAsync(pipe, header, cancellationToken);
        var responseLength = checked((int)BinaryPrimitives.ReadUInt32LittleEndian(header));
        if (responseLength is <= 0 or > FrameLimit)
            throw new InvalidOperationException("Developer Agent control response is outside the allowed size.");

        var response = new byte[responseLength];
        await ReadExactlyAsync(pipe, response, cancellationToken);
        using var document = JsonDocument.Parse(response);
        var root = document.RootElement.Clone();

        if (root.TryGetProperty("ok", out var ok) && ok.ValueKind == JsonValueKind.False)
        {
            var message = root.TryGetProperty("message", out var text)
                ? text.GetString()
                : "Developer Agent control request failed.";
            throw new InvalidOperationException(message);
        }

        return root;
    }

    private static async Task ReadExactlyAsync(Stream stream, Memory<byte> buffer, CancellationToken cancellationToken)
    {
        var read = 0;
        while (read < buffer.Length)
        {
            var count = await stream.ReadAsync(buffer[read..], cancellationToken);
            if (count == 0)
                throw new EndOfStreamException("Developer Agent closed the local control connection.");
            read += count;
        }
    }

    private sealed record ControlRequest(
        string Token,
        string Action,
        JsonElement? Network,
        JsonElement? Remote,
        string? ProfileId);

    internal static class Dpapi
    {
        [StructLayout(LayoutKind.Sequential)]
        private struct DataBlob
        {
            public int Length;
            public IntPtr Data;
        }

        [DllImport("crypt32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static extern bool CryptUnprotectData(
            ref DataBlob input,
            IntPtr description,
            IntPtr optionalEntropy,
            IntPtr reserved,
            IntPtr prompt,
            int flags,
            out DataBlob output);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern IntPtr LocalFree(IntPtr memory);

        public static byte[] Unprotect(byte[] protectedBytes)
        {
            if (protectedBytes.Length == 0)
                throw new InvalidOperationException("Developer Agent control token is empty.");

            var inputPointer = Marshal.AllocHGlobal(protectedBytes.Length);
            Marshal.Copy(protectedBytes, 0, inputPointer, protectedBytes.Length);
            var input = new DataBlob { Length = protectedBytes.Length, Data = inputPointer };

            try
            {
                if (!CryptUnprotectData(ref input, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, 0, out var output))
                    throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error(), "Cannot decrypt Developer Agent control token.");

                try
                {
                    var bytes = new byte[output.Length];
                    Marshal.Copy(output.Data, bytes, 0, output.Length);
                    return bytes;
                }
                finally
                {
                    if (output.Data != IntPtr.Zero)
                        _ = LocalFree(output.Data);
                }
            }
            finally
            {
                Marshal.FreeHGlobal(inputPointer);
            }
        }
    }
}
