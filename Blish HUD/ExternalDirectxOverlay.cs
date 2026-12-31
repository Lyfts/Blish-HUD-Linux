using Microsoft.Xna.Framework.Graphics;
using SharpDX;
using SharpDX.Direct3D11;
using SharpDX.DXGI;
using System;
using System.Collections.Concurrent;
using System.Globalization;
using System.IO;
using System.IO.MemoryMappedFiles;
using System.Linq.Expressions;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Threading;
using Texture2D = SharpDX.Direct3D11.Texture2D;

namespace Blish_HUD {
    internal static class ExternalDirectxOverlay {


        //-------------------------------------------- RENDERING ---------------------------------------------//
        public static MemoryMappedFile HeaderMMF = null;
        public static MemoryMappedViewAccessor HeaderAccesor = null;
        public static int Width = 0 ;
        public static int Height = 0;
        const string HEADERMAPNAME = "BlishHUD_Header";
        const int HEADERSIZE = 36;
        private static uint _textureIdx = 0;


        private static readonly object _writeLock = new object();

        //Double buffer for synchronicity
        private static Texture2D[] _textures2D;
        private static GraphicsDevice _cachedGraphicsDevice;
        private static SharpDX.Direct3D11.Device _device;
        private static SwapChain _swapChain;
        private static bool _copyErrorLogged;
        public static IntPtr[] SharedTextureHandles;

        //Globals
        public static bool AutoUpdatesEnabled = true;

        //Mutex the rust side can use to check if Blish is still running.
        private static Mutex _isAliveMtx = new Mutex(true, "Global\\blish_isalive_mutex");

        //Set by blish when a new frame is available, prevents having to sleep arbitrary amounts of time
        private static EventWaitHandle _wakeEvent = new EventWaitHandle(false, EventResetMode.AutoReset, "Global\\BlishHUD_WakeEvent");

        //Sent by the dll when the game window has resized. Allows better accuracy in resolution
        private static EventWaitHandle _resizeEvent = new EventWaitHandle(false, EventResetMode.ManualReset, "Global\\BlishHUD_ResizeEvent");

        //Because for some reason I can't make it work peroperly with GameService.Overlay.InterfaceHidden
        public static volatile bool InterfaceHidden = false;


        /*
            Header : [ width (u32) | height (u32) | index (u32) | sharedtextureptr1 (u64) | sharedtextureptr2 (u64) | mouseX (i32) | mouseY (i32) ]
            Body: [ Full Frame ]
         */

        private static readonly object _logLock = new object();
        private static string _logPath;
        //simple logging function to write debug messages to a file
        public static void Log(string level, string message, Exception ex = null) {
            if (_logPath == null) {
                var logsDir = Path.Combine(AppContext.BaseDirectory, "..", "logs");
                Directory.CreateDirectory(logsDir);

                string timestamp = DateTime.Now.ToString("yyyy-MM-dd_HH-mm-ss", CultureInfo.InvariantCulture);
                _logPath = Path.Combine(logsDir, $"BlishHUD-{timestamp}.log");
            }

            var now = DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss", CultureInfo.InvariantCulture);
            var logEntry = $"[{now}] [BlishHUD] [{level.ToUpper()}] {message}";

            if (ex != null) {
                logEntry += Environment.NewLine + ex + Environment.NewLine;
            }

            lock (_logLock) {
                File.AppendAllText(_logPath, logEntry + Environment.NewLine);
            }
            Console.WriteLine(logEntry);
        }

        public static void ResizeTextures(GraphicsDevice device, int width, int height) {
            try { 
                device.SetRenderTarget(null);

                var oldTextures = _textures2D;

                var desc = new Texture2DDescription {
                    Width = width,
                    Height = height,
                    MipLevels = 1,
                    ArraySize = 1,
                    Format = Format.R8G8B8A8_UNorm,
                    SampleDescription = new SampleDescription(1, 0),
                    Usage = ResourceUsage.Default,
                    BindFlags = BindFlags.ShaderResource | BindFlags.RenderTarget,
                    CpuAccessFlags = CpuAccessFlags.None,
                    OptionFlags = ResourceOptionFlags.Shared
                };

                if (_device == null || _swapChain == null || !ReferenceEquals(_cachedGraphicsDevice, device)) {
                    _device = (SharpDX.Direct3D11.Device)typeof(GraphicsDevice).GetField("_d3dDevice", BindingFlags.NonPublic | BindingFlags.Instance).GetValue(device);

                    //LogDebugInfo();

                    _swapChain = (SwapChain)typeof(GraphicsDevice).GetField("_swapChain", BindingFlags.NonPublic | BindingFlags.Instance).GetValue(device);
                    _cachedGraphicsDevice = device;
                }

                var newTextures = new Texture2D[] { new Texture2D(_device, desc), new Texture2D(_device, desc) };
                var newHandles = new IntPtr[newTextures.Length];

                for (int i = 0; i < newTextures.Length; i++) {
                    using var dxgiResource = newTextures[i].QueryInterface<SharpDX.DXGI.Resource>();
                    newHandles[i] = dxgiResource.SharedHandle;
                }

                HeaderAccesor.Write(8, _textureIdx);
                HeaderAccesor.Write(12, newHandles[0].ToInt64());
                HeaderAccesor.Write(20, newHandles[1].ToInt64());

                //Swap in new textures
                _textures2D = newTextures;
                SharedTextureHandles = newHandles;

                // Dispose old stuff
                if (oldTextures != null) {
                    foreach (var t in oldTextures) t?.Dispose();
                }
                //Notify the dll
                _wakeEvent.Set();
            } catch (Exception ex) {
                Log("ERROR", "Could not create shared textures. If you are using DXVK, make sure you are using 1.10.1 or more recent. " +
                    "If you are on MAC, try release 0.7 on github instead.", ex);
                throw;
            }
        }

        private static void LogDebugInfo() {
            var supportbgra = _device.CheckFormatSupport(Format.B8G8R8A8_UNorm);
            var supportrbga = _device.CheckFormatSupport(Format.R8G8B8A8_UNorm);
            Log("debug", $"BGRA support: {supportbgra}");
            Log("debug", $"RGBA support: {supportrbga}");
            Log("debug", "Feature Level (Upwards of minimum 40960 required): " + _device.FeatureLevel);
        }

        public static void CopyToSharedTexture(GraphicsDevice device) {
            if (HeaderAccesor == null) {
                initializeMMF();
            }
            if (_resizeEvent.WaitOne(0) || SharedTextureHandles == null) {
                uint w = 0;
                uint h = 0;
                HeaderAccesor.Read(0, out w);
                HeaderAccesor.Read(4, out h);
                if (w == 0 || h == 0) {
                    return;
                }
                Width = (int)w;
                Height = (int)h;
                ResizeTextures(device, (int)w, (int)h);
                _resizeEvent.Reset();
            }
            if (SharedTextureHandles != null) { 
                try {
                    using var texture = _swapChain.GetBackBuffer<Texture2D>(0);

                    if (texture.Description.SampleDescription.Count <= 1) {
                        _device.ImmediateContext.CopyResource(texture, _textures2D[_textureIdx]);
                    } else {
                        _device.ImmediateContext.ResolveSubresource(
                            texture,
                            0,
                            _textures2D[_textureIdx],
                            0,
                            Format.R8G8B8A8_UNorm
                        );
                    }

                    _device.ImmediateContext.Flush();
                    FlipBufferIdx();
                    _copyErrorLogged = false;
                } catch (Exception e) {
                    if (!_copyErrorLogged) {
                        _copyErrorLogged = true;
                        Log("debug", "Failed to copy textures", e);
                    }
                }
            }
        }

        private static void FlipBufferIdx() {
            HeaderAccesor.Write(8, _textureIdx);

            //Notify the dll
            _wakeEvent.Set();

            _textureIdx ^= 1;
        }
        
        private static void initializeMMF() {
            HeaderMMF = MemoryMappedFile.CreateOrOpen(HEADERMAPNAME, HEADERSIZE, MemoryMappedFileAccess.ReadWrite);
            HeaderAccesor = HeaderMMF.CreateViewAccessor(0, HEADERSIZE, MemoryMappedFileAccess.ReadWrite);

            GameService.Overlay.HideAllInterface.Value.Activated += (sender, e) => {
                if (!InterfaceHidden) {
                    ClearTextures();
                    InterfaceHidden = true;
                } else {
                    InterfaceHidden = false;
                }
            };
            //Notify the dll we're ready
            _wakeEvent.Set();
            Log("Debug", "BlishHUD started successfully.");
        }

        //Clears the textures when the overlay is hidden.
        private static void ClearTextures() {
            if (_textures2D == null) return;

            foreach (var tex in _textures2D) {
                if (tex == null) continue;

                using (var rtv = new RenderTargetView(_device, tex)) {
                    var clearColor = new Color4(0, 0, 0, 0);
                    _device.ImmediateContext.ClearRenderTargetView(rtv, clearColor);
                }
            }
            _device?.ImmediateContext?.Flush();
        }

        public static void Shutdown() {
            try {
                ClearTextures();
            } catch (Exception) {
                // Device may already be lost or disposed during shutdown.
            }

            var accessor = HeaderAccesor;
            HeaderAccesor = null;
            if (accessor != null) {
                try {
                    // Clear shared texture handles so the Nexus overlay drops the stale frame immediately
                    // while keeping width/height intact if a fast restart reuses this mapping.
                    accessor.Write(12, 0L);
                    accessor.Write(20, 0L);
                    _wakeEvent?.Set();
                } catch (Exception) {
                }
                accessor.Dispose();
            }

            var mmf = HeaderMMF;
            HeaderMMF = null;
            mmf?.Dispose();

            var textures = _textures2D;
            _textures2D = null;
            SharedTextureHandles = null;
            if (textures != null) {
                foreach (var t in textures) {
                    t?.Dispose();
                }
            }

            var mtx = _isAliveMtx;
            _isAliveMtx = null;
            mtx?.Dispose();
        }


        //---------------------------------------------- INPUT -----------------------------------------------//

        public static bool PollMousePosition(out int x, out int y) {
            var accessor = HeaderAccesor;
            if (accessor == null) {
                x = 0;
                y = 0;
                return false;
            }
            x = accessor.ReadInt32(28);
            y = accessor.ReadInt32(32);
            return true;
        }

        //--------------------------------------------- WINDOW MANAGEMENT ------------------------------------------//

        [DllImport("user32.dll", SetLastError = true)]
        static extern IntPtr SetWindowLongPtr(IntPtr hWnd, int nIndex, WndProcDelegate dwNewLong);

        [DllImport("user32.dll", SetLastError = true)]
        static extern IntPtr GetWindowLongPtr(IntPtr hWnd, int nIndex);
        [DllImport("user32.dll")]
        static extern IntPtr CallWindowProc(IntPtr lpPrevWndFunc, IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);

        [StructLayout(LayoutKind.Sequential)]
        struct WINDOWPOS {
            public IntPtr hwnd;
            public IntPtr hwndInsertAfter;
            public int x;
            public int y;
            public int cx;
            public int cy;
            public uint flags;
        }

        const int GWL_WNDPROC = -4;
        const int WM_SHOWWINDOW = 0x0018;
        const int WM_MOUSEACTIVATE = 0x0021;
        const int WM_WINDOWPOSCHANGING = 0x0046;
        const uint SWP_NOACTIVATE = 0x0010;
        const uint SWP_HIDEWINDOW = 0x0080;
        const uint SWP_SHOWWINDOW = 0x0040;
        const int MA_NOACTIVATE = 3;

        delegate IntPtr WndProcDelegate(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);

        static WndProcDelegate newWndProc;
        static IntPtr originalWndProc;

        public static void setupNewWndProc() {
            IntPtr hwnd = BlishHud.Instance.FormHandle;
            originalWndProc = GetWindowLongPtr(hwnd, GWL_WNDPROC);
            newWndProc = HookWndProc;
            SetWindowLongPtr(hwnd, GWL_WNDPROC, newWndProc);
            BlishHud.Instance.Form.Visible = false;
            BlishHud.Instance.Form.Hide();
        }
        static IntPtr CallOriginalWndProc(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam) {
            return CallWindowProc(originalWndProc, hWnd, msg, wParam, lParam);
        }


        //Prevents the window from ever showing up or stealing focus, even if Blish tries to show/position it.
        static IntPtr HookWndProc(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam) {
            if (msg == WM_SHOWWINDOW) {
                return IntPtr.Zero;
            } else if (msg == WM_MOUSEACTIVATE) {
                return (IntPtr)MA_NOACTIVATE;
            } else if (msg == WM_WINDOWPOSCHANGING) {
                unsafe {
                    WINDOWPOS* pos = (WINDOWPOS*)lParam;
                    pos->flags |= SWP_NOACTIVATE;
                    if ((pos->flags & SWP_SHOWWINDOW) != 0) {
                        pos->flags &= ~SWP_SHOWWINDOW;
                        pos->flags |= SWP_HIDEWINDOW;
                    }
                }
            }

            return CallOriginalWndProc(hWnd, msg, wParam, lParam);
        }

        //This patches audio to work on linux. Basically it stubs the methods that wine does not implement.
        //Using Harmony would be 1000% better, but it did not seem feasible due to .Net versions.

        [DllImport("kernel32")]
        private static extern bool VirtualProtect(IntPtr lpAddress, UIntPtr dwSize, uint flNewProtect, out uint lpflOldProtect);

        public static void PatchUnregisterNotifications() {
            try {
                var method = typeof(NAudio.CoreAudioApi.AudioSessionManager)
                                .GetMethod("UnregisterNotifications", BindingFlags.Instance | BindingFlags.NonPublic);
                if (method == null) return;

                //Force compile
                RuntimeHelpers.PrepareMethod(method.MethodHandle);

                IntPtr ptr = method.MethodHandle.GetFunctionPointer();

                //0xC3 = ret
                //Only on x86_64 and probably x86.
                byte[] patch = { 0xC3 };

                //Make memory writable
                VirtualProtect(ptr, (UIntPtr)patch.Length, 0x40, out uint oldProtect);

                //Patch
                Marshal.Copy(patch, 0, ptr, patch.Length);

                //Restore protect
                VirtualProtect(ptr, (UIntPtr)patch.Length, oldProtect, out _);

            } catch (Exception ex) {
                Log("Debug", "Failed to patch audio", ex);
            }
        }
    }
}