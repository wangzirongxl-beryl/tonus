using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using Spina.Generated;

namespace Tonus.App;

/// <summary>
/// Safe managed control-plane wrapper over the fixed 7-symbol <c>cabi-bytes v1</c> contract.
/// Strictly binds <c>spina_kernel</c> imports to <c>tonus_ffi.dll</c> (never falls back to an
/// unrelated <c>spina_kernel.dll</c>), verifies all 7 exports before opening, and closes handles
/// on malformed open responses.
/// </summary>
public sealed class TonusKernelClient : IDisposable
{
    private static readonly string[] RequiredExports =
    [
        "spina_kernel_abi_version",
        "spina_kernel_open",
        "spina_kernel_dispatch",
        "spina_kernel_snapshot",
        "spina_kernel_poll_effects",
        "spina_kernel_close",
        "spina_buf_free",
    ];

    private static readonly object InitLock = new();
    private static int _resolverInstalled;
    private static nint _resolvedHandle;
    private static bool _exportsVerified;
    private readonly object _lock = new();
    private nint _handle;

    public bool IsOpen
    {
        get { lock (_lock) return _handle != 0; }
    }

    static TonusKernelClient()
    {
        if (Interlocked.Exchange(ref _resolverInstalled, 1) == 0)
        {
            NativeLibrary.SetDllImportResolver(typeof(SpinaKernelBridge).Assembly, ResolveSpinaLibrary);
        }
    }

    private static nint ResolveSpinaLibrary(string libraryName, System.Reflection.Assembly assembly, DllImportSearchPath? searchPath)
    {
        if (!string.Equals(libraryName, "spina_kernel", StringComparison.OrdinalIgnoreCase))
            return 0;

        lock (InitLock)
        {
            if (_resolvedHandle != 0) return _resolvedHandle;
            string candidate = Path.Combine(AppContext.BaseDirectory, "tonus_ffi.dll");
            if (File.Exists(candidate) && NativeLibrary.TryLoad(candidate, out nint byPath))
            {
                _resolvedHandle = byPath;
                return byPath;
            }
            // Fail closed: throw instead of returning 0 (which would let .NET load an unrelated spina_kernel.dll).
            throw new DllNotFoundException($"Required native kernel '{candidate}' was not found.");
        }
    }

    private static bool EnsureExportsReady()
    {
        lock (InitLock)
        {
            if (_exportsVerified) return true;
            string candidate = Path.Combine(AppContext.BaseDirectory, "tonus_ffi.dll");
            if (!File.Exists(candidate) || !NativeLibrary.TryLoad(candidate, out nint lib))
                return false;
            foreach (var sym in RequiredExports)
            {
                if (!NativeLibrary.TryGetExport(lib, sym, out _))
                {
                    NativeLibrary.Free(lib);
                    return false;
                }
            }
            _resolvedHandle = lib;
            _exportsVerified = true;
            return true;
        }
    }

    public JsonElement? Open(string configJson = "{}")
    {
        lock (_lock)
        {
            if (_handle != 0) return SnapshotLocked();
            if (!EnsureExportsReady()) return null;
            IntPtr opened = 0;
            try
            {
                if (SpinaKernelBridge.spina_kernel_abi_version() != SpinaKernelBridge.ExpectedAbiVersion)
                    return null;

                byte[] cfgBytes = Encoding.UTF8.GetBytes(configJson);
                unsafe
                {
                    fixed (byte* ptr = cfgBytes)
                    {
                        int rc = SpinaKernelBridge.spina_kernel_open(
                            (IntPtr)ptr,
                            (nuint)cfgBytes.Length,
                            out opened,
                            out SpinaKernelBridge.SpinaBuf buf);
                        var doc = CopyAndFree(buf);
                        if (rc != 0 || opened == 0)
                            return doc;
                        if (doc is null || doc.Value.ValueKind != JsonValueKind.Object)
                        {
                            SpinaKernelBridge.spina_kernel_close(opened);
                            opened = 0;
                            return null;
                        }
                        _handle = opened;
                        opened = 0;
                        return doc;
                    }
                }
            }
            catch (DllNotFoundException)
            {
                return null;
            }
            catch (EntryPointNotFoundException)
            {
                return null;
            }
            finally
            {
                if (opened != 0)
                {
                    try { SpinaKernelBridge.spina_kernel_close(opened); }
                    catch (DllNotFoundException) { }
                    catch (EntryPointNotFoundException) { }
                }
            }
        }
    }

    public JsonElement? Dispatch(string commandJson)
    {
        lock (_lock)
        {
            if (_handle == 0) return null;
            byte[] cmdBytes = Encoding.UTF8.GetBytes(commandJson);
            try
            {
                unsafe
                {
                    fixed (byte* ptr = cmdBytes)
                    {
                        SpinaKernelBridge.spina_kernel_dispatch(
                            _handle,
                            (IntPtr)ptr,
                            (nuint)cmdBytes.Length,
                            out SpinaKernelBridge.SpinaBuf buf);
                        return CopyAndFree(buf);
                    }
                }
            }
            catch (DllNotFoundException) { return null; }
            catch (EntryPointNotFoundException) { return null; }
        }
    }

    public JsonElement? Snapshot()
    {
        lock (_lock) return SnapshotLocked();
    }

    private JsonElement? SnapshotLocked()
    {
        if (_handle == 0) return null;
        try
        {
            SpinaKernelBridge.spina_kernel_snapshot(_handle, out SpinaKernelBridge.SpinaBuf buf);
            return CopyAndFree(buf);
        }
        catch (DllNotFoundException) { return null; }
        catch (EntryPointNotFoundException) { return null; }
    }

    public JsonElement? PollEffects(uint maxItems = 16)
    {
        lock (_lock)
        {
            if (_handle == 0) return null;
            try
            {
                SpinaKernelBridge.spina_kernel_poll_effects(_handle, maxItems, out SpinaKernelBridge.SpinaBuf buf);
                return CopyAndFree(buf);
            }
            catch (DllNotFoundException) { return null; }
            catch (EntryPointNotFoundException) { return null; }
        }
    }

    private static JsonElement? CopyAndFree(SpinaKernelBridge.SpinaBuf buf)
    {
        if (buf.Ptr == 0) return null;
        try
        {
            if (buf.Len == 0 || buf.Len > int.MaxValue) return null;
            byte[] copy = new byte[(int)buf.Len];
            Marshal.Copy(buf.Ptr, copy, 0, copy.Length);
            using var doc = JsonDocument.Parse(copy);
            return doc.RootElement.Clone();
        }
        catch (JsonException)
        {
            return null;
        }
        finally
        {
            try { SpinaKernelBridge.spina_buf_free(buf); }
            catch (DllNotFoundException) { }
            catch (EntryPointNotFoundException) { }
        }
    }

    public void Dispose()
    {
        nint h;
        lock (_lock)
        {
            h = _handle;
            _handle = 0;
        }
        if (h != 0)
        {
            try { SpinaKernelBridge.spina_kernel_close(h); }
            catch (DllNotFoundException) { }
            catch (EntryPointNotFoundException) { }
        }
    }
}
