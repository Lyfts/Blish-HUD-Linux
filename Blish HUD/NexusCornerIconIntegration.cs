using Blish_HUD.Controls;
using Microsoft.Xna.Framework;
using System;
using System.IO;
using System.IO.MemoryMappedFiles;

namespace Blish_HUD {

    /// <summary>
    /// Reads Raidcore Nexus's shared memory (DL_NEXUS_LINK_&lt;pid&gt;) to dynamically offset
    /// Blish HUD's corner icons so they do not overlap with Nexus's Quick Access bar.
    /// Based on Freesnow's NexusShim module (https://github.com/dlamkins/NexusShim).
    /// </summary>
    internal static class NexusCornerIconIntegration {

        private static readonly Logger Logger = Logger.GetLogger(typeof(NexusCornerIconIntegration));

        private const string NEXUS_MM_NAME   = "DL_NEXUS_LINK_{0}";
        private const double UPDATE_INTERVAL = 750;
        private const double RETRY_INTERVAL  = 5000;
        private const uint   ICON_MODE_EXTEND = 0;

        private static MemoryMappedFile         _file;
        private static MemoryMappedViewAccessor _accessor;
        private static string                   _nexusLinkName;
        private static int                      _connectedPid;
        private static bool                     _active;
        private static double                   _lastUpdate = double.NegativeInfinity;

        internal static void Update(GameTime gameTime) {
            var gw2Process = GameService.GameIntegration.Gw2Instance.Gw2Process;
            if (gw2Process == null) {
                if (_active) {
                    Close();
                    CornerIcon.LeftOffset = 0;
                }
                return;
            }

            if (_active && gw2Process.Id != _connectedPid) {
                Close();
            }

            double now = gameTime.TotalGameTime.TotalMilliseconds;

            if (_active && now - _lastUpdate >= UPDATE_INTERVAL) {
                PollAndApplyOffset();
                _lastUpdate = now;
            } else if (!_active && now - _lastUpdate >= RETRY_INTERVAL) {
                TryOpen(gw2Process.Id);
                if (_active) {
                    PollAndApplyOffset();
                }
                _lastUpdate = now;
            }
        }

        private static void TryOpen(int gw2Pid) {
            Close();

            try {
                _nexusLinkName = string.Format(NEXUS_MM_NAME, gw2Pid);
                _file          = MemoryMappedFile.OpenExisting(_nexusLinkName, MemoryMappedFileRights.Read);
                _accessor      = _file.CreateViewAccessor(0, 49, MemoryMappedFileAccess.Read);
                _connectedPid  = gw2Pid;
                _active        = true;
                Logger.Info("Opened Nexus shared memory ({0}).", _nexusLinkName);
            } catch (FileNotFoundException) {
                Close();
            } catch (Exception ex) {
                Logger.Debug(ex, "Failed to open Nexus shared memory ({0}).", _nexusLinkName);
                Close();
            }
        }

        private static void PollAndApplyOffset() {
            if (!_active || _accessor == null) {
                return;
            }

            try {
                uint amountIcons      = _accessor.ReadUInt32(40);
                uint mode             = _accessor.ReadUInt32(44);
                bool isVerticalLayout = _accessor.ReadBoolean(48);

                uint iconCount = mode == ICON_MODE_EXTEND
                    ? (isVerticalLayout ? 1u : amountIcons)
                    : 0u;

                CornerIcon.LeftOffset = (int)(33 * (iconCount + 2));
            } catch (Exception ex) {
                Logger.Warn(ex, "Failed to read Nexus shared memory ({0}).", _nexusLinkName);
                Close();
                CornerIcon.LeftOffset = 0;
            }
        }

        private static void Close() {
            _active       = false;
            _connectedPid = 0;

            _accessor?.Dispose();
            _accessor = null;

            _file?.Dispose();
            _file = null;
        }

        internal static void Unload() {
            Close();
        }

    }

}
